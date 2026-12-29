//! Mesin latar: jadwal, satu produksi pada satu waktu, antrean publikasi terpisah, login OpenPost,
//! metrik, editor, dan animasi. Antarmuka hanya memakai `call` dan `snapshot`.

use crate::config::Settings;
use crate::db::Db;
use crate::discovery::Discovery;
use crate::editor::{self, AudioItem, Doc, Look, Overlay, Session, TextItem, TextStyle, VideoItem};
use crate::model::*;
use crate::openpost::{Account, LoginPoll, OpenPost, Workspace};
use crate::pipeline::{self, Ctx, ManualRequest};
use crate::publish::{Publisher, SharedDb, enqueue, platform_label};
use crate::{analytics, anim, fx, import, media, paths, photo, proc, render, secrets, seo, snapshot, social, tools};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Duration as Span, Utc};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use tokio::runtime::Runtime;

type Listener = Box<dyn Fn(String) + Send + Sync>;

struct Job {
    kind: &'static str,
    label: String,
    since: DateTime<Utc>,
    task: Option<tokio::task::JoinHandle<()>>,
}

#[derive(Default)]
struct Conn {
    /// off | waiting | ok | error
    login: &'static str,
    url: String,
    code: String,
    message: String,
    workspaces: Vec<Workspace>,
    accounts: Vec<Account>,
    local: &'static str,
}

#[derive(Default)]
struct State {
    settings: Settings,
    token: Option<String>,
    paused: bool,
    next_run: Option<DateTime<Utc>>,
    job: Option<Job>,
    conn: Conn,
    tools: Vec<tools::Tool>,
    installing: HashSet<String>,
    notices: VecDeque<Value>,
    notice_id: u64,
    editor: Session,
    editor_clip: Option<i64>,
    editor_title: String,
    editor_rev: u64,
    waves: HashMap<String, Option<PathBuf>>,
    preview: Option<PathBuf>,
    preparing: usize,
    /// Olahan klip berefek yang sedang berjalan atau sudah gagal, supaya tidak diulang.
    baking: HashSet<PathBuf>,
}

pub struct Engine {
    rt: Runtime,
    db: SharedDb,
    st: Mutex<State>,
    listener: OnceLock<Listener>,
    me: std::sync::Weak<Engine>,
    _lock: std::fs::File,
}

fn text<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("").trim()
}

fn id(a: &Value) -> Result<i64> {
    a["id"].as_i64().context("ID tidak ada")
}

/// Terima path biasa atau `file://` dari pemilih berkas.
pub fn local_path(s: &str) -> PathBuf {
    if s.starts_with("file:")
        && let Ok(u) = reqwest::Url::parse(s)
        && let Ok(p) = u.to_file_path()
    {
        return p;
    }
    PathBuf::from(s)
}

fn merge(a: &mut Value, b: &Value) {
    match (a, b) {
        // Peta akun diganti utuh supaya pilihan bisa dikosongkan.
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                match a.get_mut(k) {
                    Some(x) if k != "openpost_accounts" => merge(x, v),
                    _ => {
                        a.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (a, b) => *a = b.clone(),
    }
}

impl Engine {
    pub fn start() -> Result<Arc<Engine>> {
        let dir = paths::data_dir();
        std::fs::create_dir_all(&dir).with_context(|| format!("membuat {}", dir.display()))?;
        let lock = std::fs::File::create(dir.join("openklip.lock"))?;
        lock.try_lock().ok().context("OpenKlip sudah terbuka di jendela lain")?;
        render::write_fonts(&dir.join("fonts"))?;
        let db = Db::open(&paths::db_path())?;
        let settings = db.load_settings()?;
        db.save_settings(&settings)?;
        for d in [&settings.output_dir, &settings.work_dir, &settings.media_library_dir] {
            std::fs::create_dir_all(d).ok();
        }
        db.conn.execute(
            "UPDATE animations SET error='Terputus saat aplikasi ditutup', status=CASE WHEN script_json IS NULL THEN 'failed' ELSE 'review' END WHERE status IN ('writing','rendering')",
            [],
        )?;
        let mut st = State { paused: db.get_state("paused")?.as_deref() == Some("1"), settings, ..Default::default() };
        if let Some(v) = db.get_state("editor")?.and_then(|r| serde_json::from_str::<Value>(&r).ok())
            && let Ok(d) = serde_json::from_value::<Doc>(v["doc"].clone())
        {
            st.editor = Session::new(d);
            st.editor_clip = v["clip"].as_i64();
            st.editor_title = text(&v, "title").into();
        }
        let e = Arc::new_cyclic(|me| Engine {
            rt: tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime"),
            db: Arc::new(Mutex::new(db)),
            st: Mutex::new(st),
            listener: OnceLock::new(),
            me: me.clone(),
            _lock: lock,
        });
        e.boot();
        Ok(e)
    }

    pub fn on_change(&self, f: impl Fn(String) + Send + Sync + 'static) {
        let _ = self.listener.set(Box::new(f));
    }

    fn st(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn db(&self) -> MutexGuard<'_, Db> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn settings(&self) -> Settings {
        self.st().settings.clone()
    }

    fn arc(&self) -> Arc<Engine> {
        self.me.upgrade().expect("mesin aktif")
    }

    fn spawn<F: Future<Output = ()> + Send + 'static>(&self, f: impl FnOnce(Arc<Engine>) -> F) -> tokio::task::JoinHandle<()> {
        self.rt.spawn(f(self.arc()))
    }

    /// Pesan singkat di aplikasi. `kind`: info | ok | error.
    fn notice(&self, kind: &str, msg: impl Into<String>) {
        let mut s = self.st();
        s.notice_id += 1;
        let n = json!({"id":s.notice_id,"kind":kind,"text":msg.into()});
        s.notices.push_back(n);
        if s.notices.len() > 5 {
            s.notices.pop_front();
        }
    }

    fn ctx(&self) -> Ctx {
        let settings = self.settings();
        Ctx { db: self.db.clone(), discovery: Discovery::from_settings(&settings), settings }
    }

    // ---------- latar ----------

    fn boot(&self) {
        self.spawn(|e| async move {
            let mut last = String::new();
            loop {
                if let Some(l) = e.listener.get() {
                    match e.snapshot() {
                        Ok(v) => {
                            let s = v.to_string();
                            if s != last {
                                last = s.clone();
                                l(s);
                            }
                        }
                        Err(x) => tracing::error!("snapshot: {x:#}"),
                    }
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        });
        self.spawn(|e| async move {
            let t = tokio::task::spawn_blocking(|| secrets::get(secrets::OPENPOST_TOKEN)).await;
            match t {
                Ok(Ok(Some(t))) => {
                    e.st().token = Some(t);
                    e.refresh_accounts().await;
                }
                Ok(Err(x)) => e.notice("error", format!("Kredensial tersimpan tidak terbaca: {x:#}")),
                _ => {}
            }
        });
        self.spawn(|e| async move { e.check_tools().await });
        let pending = {
            let db = self.db();
            let has = |s| db.clips_with_status(s).map(|c| !c.is_empty()).unwrap_or(false);
            has(ClipStatus::Planned) || has(ClipStatus::Rendering) || db.unfinished_runs().map(|r| !r.is_empty()).unwrap_or(false)
        };
        if pending {
            let _ = self.begin("recover", "Melanjutkan pekerjaan sebelumnya", |e| async move {
                let n = pipeline::recover(&e.ctx()).await?.len();
                Ok((n > 0).then(|| format!("{n} klip yang terputus sudah selesai")))
            });
        }
        self.spawn(|e| async move {
            loop {
                e.schedule_tick();
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
        self.spawn(|e| async move {
            loop {
                e.publish_tick().await;
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        });
        self.spawn(|e| async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                e.metrics_tick().await;
                tokio::time::sleep(Duration::from_secs(1740)).await;
            }
        });
    }

    fn schedule_tick(&self) {
        let start = {
            let mut s = self.st();
            if !s.settings.schedule_enabled || s.paused {
                s.next_run = None;
                false
            } else {
                let now = Utc::now();
                let next = *s.next_run.get_or_insert(now + Span::seconds(20));
                if now >= next && s.job.is_none() {
                    s.next_run = Some(now + Span::minutes(s.settings.schedule_minutes as i64));
                    true
                } else {
                    false
                }
            }
        };
        if start {
            let _ = self.run("auto");
        }
    }

    /// Mulai satu pekerjaan produksi. Ditolak bila ada yang sedang berjalan.
    fn begin<F>(&self, kind: &'static str, label: impl Into<String>, f: impl FnOnce(Arc<Engine>) -> F) -> Result<()>
    where
        F: Future<Output = Result<Option<String>>> + Send + 'static,
    {
        let label = label.into();
        let mut s = self.st();
        if let Some(j) = &s.job {
            bail!("tunggu sampai selesai: {}", j.label);
        }
        s.job = Some(Job { kind, label, since: Utc::now(), task: None });
        let e = self.arc();
        let work = f(e.clone());
        // Kunci `st` masih dipegang, jadi tugas tidak bisa menghapus `job` sebelum pegangannya tersimpan.
        let task = self.rt.spawn(async move {
            let r = work.await;
            e.st().job = None;
            match r {
                Ok(Some(m)) => e.notice("ok", m),
                Ok(None) => {}
                Err(x) => e.notice("error", format!("{x:#}")),
            }
        });
        if let Some(j) = &mut s.job {
            j.task = Some(task);
        }
        Ok(())
    }

    fn run(&self, kind: &'static str) -> Result<()> {
        self.begin("run", "Mencari satu momen", move |e| async move {
            Ok(match pipeline::run_auto(&e.ctx(), kind).await? {
                pipeline::Outcome::Clip(_) => Some("Klip baru siap".into()),
                pipeline::Outcome::Exhausted => (kind == "manual").then(|| "Kandidat habis. Alasannya ada di Ringkasan.".into()),
            })
        })
    }

    fn stop(&self) -> Result<()> {
        let task = self.st().job.as_mut().and_then(|j| j.task.take()).context("tidak ada pekerjaan yang berjalan")?;
        self.spawn(|e| async move {
            task.abort();
            if task.await.is_ok() {
                return; // selesai sendiri tepat sebelum dihentikan
            }
            let _ = pipeline::mark_stopped(&e.db);
            let _ = e.db().conn.execute("UPDATE animations SET status='review', error='Dihentikan' WHERE status='rendering'", []);
            e.st().job = None;
            e.notice("info", "Pekerjaan dihentikan");
        });
        Ok(())
    }

    // ---------- alat ----------

    async fn check_tools(&self) {
        let t = tools::check(&self.settings()).await;
        self.st().tools = t;
    }

    fn install(&self, tool: String) -> Result<()> {
        if !self.st().installing.insert(tool.clone()) {
            bail!("sedang dipasang");
        }
        self.spawn(|e| async move {
            let mut s = e.settings();
            let r = tools::install(&mut s, &tool).await;
            if r.is_ok() {
                // Hanya path alat yang diambil, supaya perubahan pengaturan lain selama pemasangan tidak hilang.
                let p = json!({"ytdlp_path":s.ytdlp_path,"ffmpeg_path":s.ffmpeg_path,"ffprobe_path":s.ffprobe_path,"whisper_path":s.whisper_path});
                if let Err(x) = e.save_settings(&p) {
                    e.notice("error", format!("{x:#}"));
                }
            }
            e.check_tools().await;
            e.st().installing.remove(&tool);
            match r {
                Ok(()) => e.notice("ok", "Selesai dipasang"),
                Err(x) => e.notice("error", format!("Pemasangan gagal: {x:#}")),
            }
        });
        Ok(())
    }

    fn save_settings(&self, patch: &Value) -> Result<()> {
        let mut s = self.st();
        let mut v = serde_json::to_value(&s.settings)?;
        merge(&mut v, patch);
        let mut n: Settings = serde_json::from_value(v).context("pengaturan tidak valid")?;
        n.openpost_url = n.openpost_url.trim().trim_end_matches('/').into();
        n.validate()?;
        let moved = n.openpost_url != s.settings.openpost_url;
        if moved {
            // Token hanya berlaku untuk alamat lamanya; jangan pernah dikirim ke alamat baru.
            n.openpost_workspace_id.clear();
            n.openpost_accounts.clear();
            s.token = None;
            s.conn = Conn::default();
        }
        for d in [&n.output_dir, &n.work_dir, &n.media_library_dir] {
            std::fs::create_dir_all(d).with_context(|| format!("folder {} tidak bisa dibuat", d.display()))?;
        }
        if n.schedule_minutes != s.settings.schedule_minutes {
            s.next_run = None;
        }
        self.db().save_settings(&n)?;
        s.settings = n;
        drop(s);
        if moved {
            self.rt.spawn_blocking(|| secrets::delete(secrets::OPENPOST_TOKEN));
        }
        Ok(())
    }

    // ---------- OpenPost ----------

    fn api(&self) -> Result<OpenPost> {
        let s = self.st();
        let t = s.token.clone().context("belum masuk ke OpenPost")?;
        Ok(OpenPost::new(&s.settings.openpost_url, Some(t))?)
    }

    fn start_local(&self) -> Result<()> {
        if self.st().conn.local == "starting" {
            bail!("OpenPost sedang disiapkan");
        }
        self.save_settings(&json!({"openpost_url":tools::LOCAL_OPENPOST}))?;
        self.st().conn.local = "starting";
        self.spawn(|e| async move {
            let r = tools::start_local_openpost().await;
            e.st().conn.local = if r.is_ok() { "ready" } else { "error" };
            match r {
                Ok(()) => e.notice("ok", "OpenPost siap di komputer ini. Lanjut klik Masuk."),
                Err(x) => e.notice("error", format!("{x:#}")),
            }
        });
        Ok(())
    }

    fn login(&self) -> Result<()> {
        if self.st().conn.login == "waiting" {
            bail!("selesaikan dulu proses masuk di browser");
        }
        let url = self.settings().openpost_url;
        self.st().conn.login = "waiting";
        self.spawn(|e| async move {
            let r = e.login_flow(&url).await;
            {
                let mut s = e.st();
                s.conn.url.clear();
                s.conn.code.clear();
                (s.conn.login, s.conn.message) = match &r {
                    Ok(()) => ("ok", String::new()),
                    Err(x) => ("error", format!("{x:#}")),
                };
            }
            if r.is_ok() {
                e.refresh_accounts().await;
            }
        });
        Ok(())
    }

    async fn login_flow(&self, url: &str) -> Result<()> {
        let api = OpenPost::new(url, None)?;
        let d = api.start_login().await?;
        {
            let mut s = self.st();
            s.conn.url = d.verification_url.clone();
            s.conn.code = d.user_code.clone();
        }
        let end = tokio::time::Instant::now() + Duration::from_secs(d.expires_in.clamp(60, 1800));
        while tokio::time::Instant::now() < end {
            tokio::time::sleep(Duration::from_secs(d.interval.clamp(1, 30))).await;
            if self.st().conn.login != "waiting" {
                bail!("dibatalkan");
            }
            match api.poll_login(&d.device_code).await {
                Ok(LoginPoll::Approved(t)) => {
                    if self.settings().openpost_url != url {
                        bail!("alamat OpenPost berubah, coba masuk lagi");
                    }
                    let keep = t.clone();
                    let saved = tokio::task::spawn_blocking(move || secrets::set(secrets::OPENPOST_TOKEN, &keep)).await?;
                    self.st().token = Some(t);
                    // Kiriman yang tertahan karena sesi berakhir langsung dilanjutkan.
                    self.db().release_auth_holds()?;
                    if let Err(x) = saved {
                        self.notice("error", format!("Masuk berhasil, tetapi token tidak bisa disimpan: {x:#}"));
                    }
                    return Ok(());
                }
                Ok(LoginPoll::Pending) => {}
                Ok(LoginPoll::Denied) => bail!("akses ditolak di OpenPost"),
                Ok(LoginPoll::Expired) => bail!("kode masuk kedaluwarsa, coba lagi"),
                Err(x) => tracing::warn!("cek login: {x}"),
            }
        }
        bail!("kode masuk kedaluwarsa, coba lagi")
    }

    /// Muat ruang kerja dan akun, lalu pasangkan otomatis akun pertama tiap platform.
    async fn refresh_accounts(&self) {
        if let Err(x) = self.load_accounts().await {
            let mut s = self.st();
            s.conn.login = "error";
            s.conn.message = format!("{x:#}");
        }
    }

    async fn load_accounts(&self) -> Result<()> {
        let api = self.api()?;
        let mut all = api.workspaces().await?;
        if all.is_empty() {
            // Akun OpenPost yang baru dibuat belum punya ruang kerja.
            api.create_workspace("OpenKlip").await?;
            all = api.workspaces().await?;
        }
        let ws: Vec<Workspace> = all.into_iter().filter(|w| w.can_edit).collect();
        let cur = self.settings();
        let w = ws.iter().find(|w| w.id == cur.openpost_workspace_id).or(ws.first()).context("OpenPost belum punya ruang kerja yang bisa diedit")?;
        let wid = w.id.clone();
        let list: Vec<Account> = api.accounts(&wid).await?.into_iter().filter(|a| !a.messaging_only).collect();
        let mut map = std::collections::BTreeMap::new();
        for p in &cur.platforms {
            let mine: Vec<&Account> = list.iter().filter(|a| &a.platform == p && a.is_active).collect();
            let keep = cur.openpost_accounts.get(p);
            if let Some(a) = mine.iter().find(|a| Some(&a.id) == keep).or(mine.first()) {
                map.insert(p.clone(), a.id.clone());
            }
        }
        {
            let mut s = self.st();
            s.conn.workspaces = ws;
            s.conn.accounts = list;
            s.conn.login = "ok";
            s.conn.message.clear();
        }
        if wid != cur.openpost_workspace_id || map != cur.openpost_accounts {
            self.save_settings(&json!({"openpost_workspace_id":wid,"openpost_accounts":map}))?;
        }
        Ok(())
    }

    async fn publish_tick(&self) {
        let s = self.settings();
        if s.publishing_enabled
            && let Ok(api) = self.api()
            && let Err(x) = (Publisher { db: &self.db, settings: &s, api: &api }).tick().await
        {
            tracing::error!("antrean publikasi: {x:#}");
        }
        // Dibaca dari database, jadi publikasi yang terbit tepat sebelum aplikasi tertutup tetap diberitakan.
        let done = self.db().publications_with_status(&[PublicationStatus::Published]).unwrap_or_default();
        for p in done.into_iter().filter(|p| p.notified_at.is_none()) {
            let title = {
                let db = self.db();
                if !db.claim_notification(&p.id).unwrap_or(false) {
                    continue;
                }
                db.clip(p.clip_id).ok().flatten().and_then(|c| c.title).unwrap_or_default()
            };
            let head = format!("Terbit di {}", platform_label(&p.platform));
            self.notice("ok", format!("{head}: {title}"));
            tokio::task::spawn_blocking(move || {
                if let Err(x) = notify_rust::Notification::new().appname("OpenKlip").summary(&head).body(&title).show() {
                    tracing::warn!("notifikasi: {x}");
                }
            });
        }
    }

    /// Ambil metrik ketika unggahan melewati umur 24, 72, dan 168 jam.
    async fn metrics_tick(&self) {
        let (Ok(api), s) = (self.api(), self.settings()) else { return };
        let list = self.db().published_for_metrics().unwrap_or_default();
        for (p, _, at) in list {
            let Some(rid) = &p.request_id else { continue };
            let age = (Utc::now() - at).num_hours();
            let Some(bucket) = analytics::age_bucket(at, Utc::now()) else { continue };
            let have = self.db().metric_times(&p.id).unwrap_or_default();
            if age > 240 || have.iter().any(|t| analytics::age_bucket(at, *t) == Some(bucket)) {
                continue;
            }
            match api.post_analytics(&s.openpost_workspace_id, rid).await {
                Ok(v) => {
                    if let Some(m) = analytics::parse_openpost(&v)
                        && let Err(x) = self.db().add_metrics(&p.id, &m)
                    {
                        tracing::error!("simpan metrik: {x:#}");
                    }
                }
                Err(x) => tracing::warn!("metrik {}: {x}", p.id),
            }
        }
    }

    // ---------- klip ----------

    fn post_clip(&self, clip: i64) -> Result<String> {
        let s = self.settings();
        if self.st().token.is_none() || s.openpost_accounts.is_empty() {
            bail!("hubungkan akun medsos dulu di Pengaturan › Posting");
        }
        if !s.publishing_enabled {
            bail!("posting masih dimatikan. Nyalakan dulu di Pengaturan › Posting.");
        }
        let db = self.db();
        let c = db.clip(clip)?.context("klip tidak ditemukan")?;
        if c.kind == "manual" {
            bail!("klip manual hanya untuk ekspor lokal");
        }
        if ![ClipStatus::Ready.code(), ClipStatus::Queued.code()].contains(&c.status.as_str()) {
            bail!("klip belum siap diposting");
        }
        let n = enqueue(&db, &s, clip)?.len();
        db.set_clip_status(clip, ClipStatus::Queued, &format!("Diantrekan ke {n} tujuan oleh pengguna"))?;
        Ok(format!("Diantrekan ke {n} tujuan"))
    }

    fn set_copy(&self, a: &Value) -> Result<()> {
        let db = self.db();
        let clip = id(a)?;
        let c = db.clip(clip)?.context("klip tidak ditemukan")?;
        if !db.publications_for_clip(clip)?.is_empty() {
            bail!("klip sudah masuk antrean, teksnya tidak bisa diubah lagi");
        }
        let (title, desc) = (text(a, "title"), text(a, "description"));
        if title.is_empty() || title.chars().count() > 100 {
            bail!("judul harus 1–100 karakter");
        }
        let tags: Vec<String> = text(a, "hashtags").split_whitespace().map(|h| format!("#{}", h.trim_start_matches('#'))).collect();
        db.set_clip_copy(clip, title, desc, &tags.join(" "))?;
        let hook = c.plan_json.and_then(|p| serde_json::from_str::<Value>(&p).ok()).and_then(|p| p["hook"].as_str().map(String::from)).unwrap_or_default();
        db.set_clip_seo(clip, &seo::score(title, &hook, desc, &tags, c.duration_s.unwrap_or(0.0), None))
    }

    // ---------- editor ----------

    fn editor_json(s: &State) -> Value {
        let (u, r) = s.editor.can();
        json!({"doc":s.editor.doc,"undo":u,"redo":r,"clip":s.editor_clip,"title":s.editor_title,"rev":s.editor_rev,"duration":s.editor.doc.duration()})
    }

    fn save_editor(&self, s: &State) -> Result<()> {
        self.db().set_state("editor", &json!({"doc":s.editor.doc,"clip":s.editor_clip,"title":s.editor_title}).to_string())
    }

    fn open_editor(&self, doc: Doc, clip: Option<i64>, title: String) -> Result<Value> {
        let mut s = self.st();
        s.editor = Session::new(doc);
        s.editor_clip = clip;
        s.editor_title = title;
        s.editor_rev += 1;
        self.save_editor(&s)?;
        Ok(Self::editor_json(&s))
    }

    fn edit<T>(&self, f: impl FnOnce(&mut Doc) -> Result<T>) -> Result<Value> {
        let mut s = self.st();
        s.editor.edit(f)?;
        s.editor_rev += 1;
        self.save_editor(&s)?;
        Ok(Self::editor_json(&s))
    }

    /// Tugas editor di latar: menganalisis atau menyiapkan media lalu mengubah dokumen.
    fn prepare<F: Future<Output = Result<Option<String>>> + Send + 'static>(&self, what: &'static str, f: impl FnOnce(Arc<Engine>) -> F) {
        self.st().preparing += 1;
        let work = f(self.arc());
        self.spawn(|e| async move {
            let r = work.await;
            e.st().preparing -= 1;
            match r {
                Ok(Some(m)) => e.notice("ok", m),
                Ok(None) => {}
                Err(x) => e.notice("error", format!("{what}: {x:#}")),
            }
        });
    }

    /// Tambah footage, foto, atau suara. Video dengan codec lain disiapkan dulu di latar.
    fn add_media(&self, path: PathBuf, at: f64) -> Result<()> {
        if !path.is_file() {
            bail!("berkas tidak ditemukan");
        }
        self.prepare("Berkas tidak bisa ditambahkan", move |e| async move { e.import_media(&path, at).await.map(|_| None) });
        Ok(())
    }

    /// Klip video yang dipilih, atau yang berada di waktu `t`.
    fn video_at(&self, a: &Value) -> Result<VideoItem> {
        let s = self.st();
        let v = &s.editor.doc.video;
        let t = a["t"].as_f64().unwrap_or(0.0);
        let by_id = a["id"].as_u64().and_then(|i| v.iter().find(|x| x.id as u64 == i));
        let v = by_id.or_else(|| v.iter().find(|x| t >= x.start && t < x.start + x.dur)).context("pilih klip video dulu")?;
        if v.src.is_empty() {
            bail!("klip ini kosong");
        }
        Ok(v.clone())
    }

    /// Klip yang dianalisis harus belum berubah saat hasilnya datang.
    fn unchanged(d: &Doc, v: &VideoItem) -> Result<VideoItem> {
        d.video.iter().find(|x| x.id == v.id && x.src == v.src && x.inp == v.inp && x.dur == v.dur && x.fx.speed == v.fx.speed && x.fx.reverse == v.fx.reverse)
            .cloned()
            .context("klip berubah selama diperiksa, coba lagi")
    }

    fn overlay(&self, a: &Value) -> Result<()> {
        let t = a["t"].as_f64().unwrap_or(0.0).max(0.0);
        let shape = text(a, "shape").to_string();
        let path = local_path(text(a, "path"));
        let s = self.settings();
        self.prepare("Lapisan tidak bisa ditambahkan", move |e| async move {
            let base = Overlay { start: editor::snap(t), ..Default::default() };
            let o = if !shape.is_empty() {
                let (p, aspect) = fx::shape_png(&s, &shape, &base.color)?;
                Overlay { src: p.to_string_lossy().into_owned(), shape, aspect, ..base }
            } else {
                let p = std::path::absolute(&path)?;
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
                if fx::IMAGE_EXT.contains(&ext.as_str()) {
                    // Disalin sebagai PNG supaya orientasi kamera dan format yang jarang tetap aman.
                    let (q, w, h) = tokio::task::spawn_blocking(move || photo::process(&s, &p, &photo::Adjust::default(), 2400)).await??;
                    Overlay { src: q.to_string_lossy().into_owned(), aspect: w as f64 / h.max(1) as f64, ..base }
                } else {
                    let i = render::probe(&s, &p).await?;
                    Overlay {
                        src: p.to_string_lossy().into_owned(), video: true, dur: i.duration, src_dur: i.duration, has_audio: i.audio_codec.is_some(),
                        aspect: i.width as f64 / i.height.max(1) as f64, ..base
                    }
                }
            };
            e.edit(|d| {
                let id = d.id();
                d.overlay.push(Overlay { id, ..o });
                Ok(())
            })?;
            Ok(None)
        });
        Ok(())
    }

    fn captions(d: &mut Doc, cues: Vec<(f64, f64, String)>) {
        let look = d.text.iter().find(|t| t.style.caption).cloned();
        d.text.retain(|t| !t.style.caption);
        for (a, b, text) in cues {
            for (at, dur, text) in anim::captions(&text, a, b - a) {
                let base = look.clone().unwrap_or_else(|| TextItem { style: TextStyle { caption: true, ..Default::default() }, ..TextItem::new("", 0.0, 1.0, 78.0, 0.78) });
                d.push_text(TextItem { text, start: at, dur, ..base });
            }
        }
    }

    fn editor_task(&self, name: &str, a: &Value) -> Result<()> {
        let s = self.settings();
        match name {
            "editor.scenes" | "editor.silence" => {
                let v = self.video_at(a)?;
                if v.fx.reverse {
                    bail!("matikan putar mundur dulu");
                }
                let scenes = name == "editor.scenes";
                self.prepare(if scenes { "Adegan tidak bisa dicari" } else { "Jeda tidak bisa dicari" }, move |e| async move {
                    let at = |v: &VideoItem, t: f64| v.start + (t - v.inp) / v.fx.speed;
                    if scenes {
                        let cuts = fx::scenes(&s, &v.src, v.inp, v.span()).await?;
                        let mut n = 0;
                        e.edit(|d| {
                            let v = Self::unchanged(d, &v)?;
                            for c in cuts.iter().rev() {
                                n += usize::from(d.split(v.id, at(&v, *c)).is_ok());
                            }
                            Ok(())
                        })?;
                        return Ok(Some(if n == 0 { "Tidak ada pergantian adegan".into() } else { format!("Klip dipotong di {n} pergantian adegan") }));
                    }
                    if !v.has_audio {
                        bail!("klip ini tidak bersuara");
                    }
                    let gaps = fx::silences(&s, &v.src, v.inp, v.span(), 0.6).await?;
                    let total: f64 = gaps.iter().map(|g| (g.1 - g.0) / v.fx.speed).sum();
                    e.edit(|d| {
                        let v = Self::unchanged(d, &v)?;
                        for (x, y) in gaps.iter().rev() {
                            d.cut_range(at(&v, *x), at(&v, *y).min(v.start + v.dur))?;
                        }
                        Ok(())
                    })?;
                    Ok(Some(if gaps.is_empty() { "Tidak ada jeda panjang".into() } else { format!("{} jeda dibuang, video lebih pendek {total:.1} detik", gaps.len()) }))
                });
            }
            "editor.beats" => {
                let i = a["id"].as_u64().context("pilih musik di timeline dulu")? as u32;
                let au = self.st().editor.doc.audio.iter().find(|x| x.id == i).cloned().context("pilih musik di timeline dulu")?;
                self.prepare("Ketukan tidak bisa dicari", move |e| async move {
                    let b = fx::beats(&s, &au.src, au.inp, au.dur).await?;
                    let n = b.len();
                    e.edit(|d| {
                        d.markers = b.iter().map(|t| editor::snap(au.start + t - au.inp)).collect();
                        Ok(())
                    })?;
                    Ok(Some(if n == 0 { "Ketukan tidak terdeteksi".into() } else { format!("{n} ketukan ditandai. Klip menempel ke tanda saat digeser.") }))
                });
            }
            "editor.freeze" | "editor.save_frame" => {
                let v = self.video_at(a)?;
                let t = a["t"].as_f64().unwrap_or(0.0).clamp(v.start, v.start + v.dur - 0.05);
                let off = (t - v.start) * v.fx.speed;
                let at = if v.fx.reverse { v.inp + v.span() - off } else { v.inp + off };
                let save = name == "editor.save_frame";
                self.prepare("Gambar tidak bisa diambil", move |e| async move {
                    let dir = if save { s.output_dir.join("foto") } else { s.work_dir.join("footage") };
                    std::fs::create_dir_all(&dir)?;
                    let png = dir.join(format!("frame-{}.png", Utc::now().format("%Y%m%d-%H%M%S%3f")));
                    fx::frame(&s, &v.src, at, &png).await?;
                    if save {
                        return Ok(Some(format!("Gambar disimpan: {}", png.display())));
                    }
                    let still = fx::still_video(&s, &png, 20.0).await?;
                    e.edit(|d| {
                        let v = Self::unchanged(d, &v)?;
                        let _ = d.split(v.id, t);
                        d.insert_video(VideoItem {
                            zoom: v.zoom, fx: fx::Fx { speed: 1.0, reverse: false, motion: String::new(), stabilize: false, ..v.fx.clone() },
                            ..VideoItem::new(still.to_string_lossy().into_owned(), 2.0, 20.0, v.look, false)
                        }, t);
                        Ok(())
                    })?;
                    Ok(None)
                });
            }
            "editor.transcribe" => {
                let list: Vec<VideoItem> = self.st().editor.doc.video.iter().filter(|v| v.has_audio && !v.muted && !v.fx.reverse).cloned().collect();
                if list.is_empty() {
                    bail!("tidak ada klip bersuara");
                }
                if !fx::whisper_model().exists() {
                    bail!("pasang dulu Teks otomatis di Pengaturan › Alat");
                }
                self.prepare("Teks otomatis gagal", move |e| async move {
                    let mut cues = vec![];
                    for v in &list {
                        // Klip tanpa ucapan bukan kegagalan.
                        let Ok(t) = fx::transcribe(&s, &v.src, v.inp, v.span()).await else { continue };
                        for c in t.cues.iter().filter(|c| !c.text.starts_with(['[', '('])) {
                            let at = |x: f64| v.start + ((x - v.inp) / v.fx.speed).clamp(0.0, v.dur);
                            if at(c.end) - at(c.start) > 0.1 {
                                cues.push((at(c.start), at(c.end), c.text.clone()));
                            }
                        }
                    }
                    if cues.is_empty() {
                        bail!("tidak ada ucapan yang terbaca");
                    }
                    e.edit(|d| {
                        for v in &list {
                            Self::unchanged(d, v)?;
                        }
                        Self::captions(d, cues);
                        Ok(())
                    })?;
                    Ok(Some("Subtitle selesai. Periksa ejaannya sebelum diekspor.".into()))
                });
            }
            _ => bail!("perintah tidak dikenal: {name}"),
        }
        Ok(())
    }

    /// Berkas untuk pratinjau klip berefek. `null` selama masih diolah.
    fn baked(&self, i: u32) -> Result<Value> {
        let v = self.st().editor.doc.video.iter().find(|v| v.id == i).cloned().context("klip tidak ditemukan")?;
        let s = self.settings();
        let Some(p) = fx::baked_path(&s, &v) else { return Ok(json!(v.src)) };
        if p.exists() {
            return Ok(json!(p));
        }
        if self.st().baking.insert(p.clone()) {
            self.spawn(|e| async move {
                // Tunggu sebentar supaya geseran slider tidak memicu banyak olahan.
                tokio::time::sleep(Duration::from_millis(500)).await;
                let still = e.st().editor.doc.video.iter().any(|x| x.id == v.id && x.src == v.src && x.inp == v.inp && x.dur == v.dur && x.fx == v.fx);
                let r = if still { fx::bake(&s, &v).await.map(|_| true) } else { Ok(false) };
                let mut st = e.st();
                st.baking.remove(&p);
                st.editor_rev += 1;
                drop(st);
                if let Err(x) = r {
                    // Tanda gagal mencegah olahan yang sama diulang terus.
                    e.st().baking.insert(p);
                    e.notice("error", format!("Efek tidak bisa diterapkan: {x:#}"));
                }
            });
        }
        Ok(Value::Null)
    }

    async fn import_media(&self, path: &Path, at: f64) -> Result<()> {
        let s = self.settings();
        let path = std::path::absolute(path)?;
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if fx::IMAGE_EXT.contains(&ext.as_str()) {
            let s2 = s.clone();
            let (png, w, h) = tokio::task::spawn_blocking(move || photo::process(&s2, &path, &photo::Adjust::default(), 2400)).await??;
            let v = fx::still_video(&s, &png, 30.0).await?;
            let look = if h > w { Look::Cover } else { Look::Framed };
            self.edit(move |d| {
                d.insert_video(VideoItem::new(v.to_string_lossy().into_owned(), 4.0, 30.0, look, false), at);
                Ok(())
            })?;
            return Ok(());
        }
        if !media::VIDEO_EXT.contains(&ext.as_str()) {
            let dur = render::audio_duration(&s, &path).await.context("bukan berkas video atau audio")?;
            let src = path.to_string_lossy().into_owned();
            self.edit(move |d| {
                let id = d.id();
                d.audio.push(AudioItem { id, ..AudioItem::new(src, crate::editor::snap(at), dur) });
                Ok(())
            })?;
            return Ok(());
        }
        let mut info = render::probe(&s, &path).await?;
        let mut src = path.clone();
        if info.video_codec != "h264" || info.audio_codec.as_deref().is_some_and(|a| a != "aac") {
            let out = s.work_dir.join("footage").join(format!("{}.mp4", uuid::Uuid::new_v4()));
            render::normalize_span(&s, &path, 0.0, info.duration, &out).await?;
            info = render::probe(&s, &out).await?;
            src = out;
        }
        let look = if info.height > info.width { Look::Cover } else { Look::Framed };
        self.edit(move |d| {
            d.insert_video(VideoItem::new(src.to_string_lossy().into_owned(), info.duration, info.duration, look, info.audio_codec.is_some()), at);
            Ok(())
        })?;
        Ok(())
    }

    /// Gambar gelombang suara untuk satu berkas; dibuat sekali lalu disimpan.
    fn wave(&self, src: &str) -> Value {
        if let Some(w) = self.st().waves.get(src) {
            return json!(w);
        }
        let s = self.settings();
        let mtime = std::fs::metadata(src).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hash::hash(&(src, mtime), &mut h);
        let out = s.work_dir.join("gelombang").join(format!("{:016x}.png", std::hash::Hasher::finish(&h)));
        if out.exists() {
            self.st().waves.insert(src.into(), Some(out.clone()));
            return json!(out);
        }
        self.st().waves.insert(src.into(), None);
        let src = src.to_string();
        self.spawn(|e| async move {
            let _ = std::fs::create_dir_all(out.parent().unwrap());
            let mut c = proc::cmd(&s.ffmpeg_path);
            c.args(["-v", "error", "-y", "-i"]).arg(&src).args(["-filter_complex", "[0:a]aformat=channel_layouts=mono,showwavespic=s=6000x80:colors=white:scale=sqrt", "-frames:v", "1"]).arg(&out);
            if proc::run(c, Duration::from_secs(300), "gelombang suara").await.is_ok() {
                let mut s = e.st();
                s.waves.insert(src, Some(out));
                s.editor_rev += 1;
            }
        });
        Value::Null
    }

    /// 24 gambar kecil berjajar untuk isi klip di timeline. `null` selama disiapkan.
    fn thumbs(&self, src: &str) -> Value {
        const N: usize = 24;
        let key = format!("gambar:{src}");
        if let Some(w) = self.st().waves.get(&key) {
            return json!(w);
        }
        self.st().waves.insert(key.clone(), None);
        let s = self.settings();
        let src = src.to_string();
        self.spawn(|e| async move {
            let r: Result<PathBuf> = async {
                let info = render::probe(&s, Path::new(&src)).await?;
                let m = std::fs::metadata(&src)?;
                let mut h = std::collections::hash_map::DefaultHasher::new();
                std::hash::Hash::hash(&(&src, m.len(), m.modified().ok()), &mut h);
                let out = std::path::absolute(s.work_dir.join("gelombang").join(format!("g{:016x}.png", std::hash::Hasher::finish(&h))))?;
                if out.exists() {
                    return Ok(out);
                }
                std::fs::create_dir_all(out.parent().unwrap())?;
                let mut c = proc::cmd(&s.ffmpeg_path);
                c.args(["-v", "error", "-y"]);
                let mut fc = String::new();
                for i in 0..N {
                    let t = info.duration * (i as f64 + 0.5) / N as f64;
                    c.args(["-ss", &format!("{t:.3}"), "-t", "1", "-i", &src]);
                    fc += &format!("[{i}:v]trim=end_frame=1,scale=128:72:force_original_aspect_ratio=increase,crop=128:72,setsar=1,format=rgb24[g{i}];");
                }
                fc += &(0..N).map(|i| format!("[g{i}]")).collect::<String>();
                fc += &format!("hstack=inputs={N}[o]");
                c.args(["-filter_complex", &fc, "-map", "[o]", "-frames:v", "1"]).arg(&out);
                proc::run(c, Duration::from_secs(300), "gambar klip").await?;
                Ok(out)
            }
            .await;
            if let Ok(out) = r {
                let mut s = e.st();
                s.waves.insert(key, Some(out));
                s.editor_rev += 1;
            }
        });
        Value::Null
    }

    /// Render dokumen apa adanya untuk ditonton di editor.
    fn preview(&self) -> Result<()> {
        let doc = self.st().editor.doc.clone();
        let s = self.settings();
        if doc.video.is_empty() {
            bail!("tambahkan footage dulu");
        }
        self.prepare("Pratinjau gagal dibuat", move |e| async move {
            let dir = std::path::absolute(s.work_dir.join("pratinjau"))?;
            if dir.exists() {
                std::fs::remove_dir_all(&dir)?;
            }
            let out = dir.join(format!("{}.mp4", Utc::now().timestamp_millis()));
            let wm = Some(PathBuf::from(&s.watermark_path)).filter(|p| !p.as_os_str().is_empty() && p.exists());
            render::render_doc(&s, &doc, wm.as_deref(), &out, &dir.join("kerja")).await?;
            e.st().preview = Some(out);
            Ok(None)
        });
        Ok(())
    }

    fn export(&self, title: String, format: String) -> Result<()> {
        let (doc, clip) = {
            let mut s = self.st();
            s.editor_title = title.clone();
            (s.editor.doc.clone(), s.editor_clip)
        };
        if doc.video.is_empty() {
            bail!("tambahkan footage dulu");
        }
        if title.is_empty() {
            bail!("isi judul klip dulu");
        }
        self.begin("export", format!("Mengekspor {title}"), move |e| async move {
            let s = e.settings();
            if format == "gif" || format == "mp3" {
                let dir = s.work_dir.join("ekspor");
                let mp4 = dir.join("sementara.mp4");
                render::render_doc(&s, &doc, None, &mp4, &dir).await?;
                let out = pipeline::output_path(&s, &title, Utc::now().timestamp()).with_extension(&format);
                let mut c = proc::cmd(&s.ffmpeg_path);
                c.args(["-v", "error", "-y", "-i"]).arg(&mp4);
                if format == "gif" {
                    c.args(["-filter_complex", "fps=12,scale=480:-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"]);
                } else {
                    c.args(["-vn", "-b:a", "192k"]);
                }
                c.arg(&out);
                proc::run(c, Duration::from_secs(1800), "ekspor").await?;
                return Ok(Some(format!("Tersimpan: {}", out.display())));
            }
            let new_clip = |doc: &Doc| -> Result<i64> {
                let db = e.db();
                let id = db.create_clip(None, "edit", None, None, None, "{}")?;
                db.set_clip_doc(id, doc)?;
                Ok(id)
            };
            // Klip yang sudah masuk antrean tidak diubah; hasil edit menjadi klip baru.
            let existing = clip.filter(|c| e.db().publications_for_clip(*c).map(|p| p.is_empty()).unwrap_or(false));
            let old = existing.and_then(|c| e.db().clip(c).ok().flatten());
            let id = match &old {
                Some(c) => c.id,
                None => new_clip(&doc)?,
            };
            let mut out = pipeline::output_path(&s, &title, id);
            let mut n = 1;
            while out.exists() {
                n += 1;
                out = pipeline::output_path(&s, &format!("{title} v{n}"), id);
            }
            let wm = Some(PathBuf::from(&s.watermark_path)).filter(|p| !p.as_os_str().is_empty() && p.exists());
            let r = render::render_doc(&s, &doc, wm.as_deref(), &out, &pipeline::clip_dir(&s, id)).await;
            let db = e.db();
            let (info, engine) = match r {
                Ok(x) => x,
                Err(x) => {
                    // Klip lama tetap utuh; hanya klip baru yang gagal ditandai.
                    if old.is_none() {
                        db.set_clip_status(id, ClipStatus::Failed, &format!("{x:#}"))?;
                    }
                    return Err(x.context("ekspor"));
                }
            };
            let (desc, tags) = old.as_ref().map(|c| (c.description.clone().unwrap_or_default(), c.hashtags.clone().unwrap_or_default())).unwrap_or_default();
            db.set_clip_output(id, &out.to_string_lossy(), info.duration, &title, &desc, &tags)?;
            db.set_clip_doc(id, &doc)?;
            let hook = doc.text.first().map(|t| t.text.clone()).unwrap_or_default();
            let list: Vec<String> = tags.split_whitespace().map(String::from).collect();
            db.set_clip_seo(id, &seo::score(&title, &hook, &desc, &list, info.duration, None))?;
            let st = if old.as_ref().map(|c| c.kind == "manual").unwrap_or(false) { ClipStatus::Exported } else { ClipStatus::Ready };
            db.set_clip_status(id, st, &format!("Diekspor dari editor ({engine}, {:.0} dtk)", info.duration))?;
            drop(db);
            let mut s = e.st();
            // Pengguna mungkin sudah membuka proyek lain selama ekspor.
            if s.editor_clip == clip {
                s.editor_clip = Some(id);
                s.editor_rev += 1;
                e.save_editor(&s)?;
            }
            Ok(Some(format!("Tersimpan: {}", out.display())))
        })
    }

    // ---------- animasi ----------

    fn anim_dir(&self, id: i64) -> PathBuf {
        self.st().settings.work_dir.join(format!("animasi{id}"))
    }

    fn anim_write(&self, aid: i64, feedback: Option<String>) -> Result<()> {
        let (idea, style, scenes, current) = self.db().animation(aid)?;
        self.db().set_animation(aid, "writing", None, None, None)?;
        let dir = self.anim_dir(aid);
        self.spawn(|e| async move {
            let s = e.settings();
            let r = match (&feedback, &current) {
                (Some(f), Some(c)) => anim::revise_script(&s, &dir, &idea, style.as_deref(), c, f).await,
                _ => anim::write_script(&s, &dir, &idea, style.as_deref(), scenes).await,
            };
            let db = e.db();
            let _ = match r {
                Ok(x) => db.set_animation(aid, "review", Some(&x), None, None),
                Err(x) => db.set_animation(aid, if current.is_some() { "review" } else { "failed" }, None, None, Some(&format!("{x:#}"))),
            };
        });
        Ok(())
    }

    fn anim_render(&self, aid: i64) -> Result<()> {
        let script = self.db().animation(aid)?.3.context("naskah belum ada")?;
        anim::validate(&script)?;
        let dir = self.anim_dir(aid);
        self.begin("animation", format!("Membuat animasi {}", script.title), move |e| async move {
            e.db().set_animation(aid, "rendering", None, None, None)?;
            let r = e.anim_build(aid, &script, &dir).await;
            if let Err(x) = &r {
                e.db().set_animation(aid, "review", None, None, Some(&format!("{x:#}")))?;
            }
            r.map(|_| Some("Animasi siap. Cek di Klip sebelum diposting.".into()))
        })
    }

    async fn anim_build(&self, aid: i64, script: &anim::Script, dir: &Path) -> Result<()> {
        let s = self.settings();
        let e = self.arc();
        let doc = anim::build(&s, dir, script, &move |m| {
            if let Some(j) = &mut e.st().job {
                j.label = m;
            }
        })
        .await?;
        let first = script.scenes.first().map(|s| s.narration.clone()).unwrap_or_default();
        let clip = self.db().create_clip(None, "animation", None, None, None, &json!({"hook":first}).to_string())?;
        self.db().set_clip_status(clip, ClipStatus::Rendering, "Menyusun adegan")?;
        let out = pipeline::output_path(&s, &script.title, clip);
        let r = render::render_doc(&s, &doc, None, &out, dir).await;
        let db = self.db();
        match r {
            Ok((info, engine)) => {
                db.set_clip_output(clip, &out.to_string_lossy(), info.duration, &script.title, &script.description, &script.hashtags.join(" "))?;
                db.set_clip_doc(clip, &doc)?;
                db.set_clip_seo(clip, &seo::score(&script.title, &first, &script.description, &script.hashtags, info.duration, None))?;
                db.set_clip_status(clip, ClipStatus::Ready, &format!("Animasi selesai ({engine}, {:.0} dtk)", info.duration))?;
                db.set_animation(aid, "ready", None, Some(clip), None)
            }
            Err(x) => {
                db.set_clip_status(clip, ClipStatus::Failed, &format!("{x:#}"))?;
                Err(x)
            }
        }
    }

    // ---------- antarmuka ----------

    pub fn snapshot(&self) -> Result<Value> {
        let settings = self.settings();
        let mut v = snapshot::build(&self.db(), &settings)?;
        let s = self.st();
        let extra = json!({
            "paused": s.paused, "next_run": s.next_run,
            "job": s.job.as_ref().map(|j| json!({"kind":j.kind,"label":j.label,"since":j.since})),
            "openpost": {
                "connected": s.token.is_some(), "login": s.conn.login, "url": s.conn.url, "code": s.conn.code, "message": s.conn.message, "local": s.conn.local,
                "workspaces": s.conn.workspaces.iter().map(|w| json!({"id":w.id,"name":w.name})).collect::<Vec<_>>(), "accounts": s.conn.accounts,
            },
            "tools": s.tools.iter().map(|t| {
                let mut x = json!(t);
                x["installing"] = json!(s.installing.contains(t.id));
                x
            }).collect::<Vec<_>>(),
            "notices": s.notices, "editor_rev": s.editor_rev, "editor_clip": s.editor_clip, "preparing": s.preparing > 0, "preview": s.preview,
        });
        merge(&mut v, &extra);
        Ok(v)
    }

    /// Perintah sosial media: hasilnya dikirim lewat `done` setelah OpenPost menjawab.
    pub fn request(&self, name: &str, a: Value, done: impl FnOnce(Result<Value>) + Send + 'static) {
        let name = name.to_string();
        self.rt.spawn({
            let e = self.arc();
            async move {
                let r = async {
                    // Olah foto berat, jadi tidak di utas antarmuka.
                    if name == "photo.process" {
                        return tokio::task::spawn_blocking(move || e.call(&name, &a)).await?;
                    }
                    let api = e.api()?;
                    let ws = e.settings().openpost_workspace_id;
                    if ws.is_empty() {
                        bail!("pilih workspace OpenPost dulu di Pengaturan");
                    }
                    social::call(&api, &ws, &name, &a).await
                };
                done(r.await)
            }
        });
    }

    /// Jalankan perintah antarmuka. Pekerjaan panjang dijalankan di latar.
    pub fn call(&self, name: &str, a: &Value) -> Result<Value> {
        let ok = |m: &str| Ok(json!({"message":m}));
        let num = |k: &str| a[k].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0);
        let item = || a["id"].as_u64().map(|x| x as u32).context("pilih klip di timeline dulu");
        match name {
            "run.now" => self.run("manual")?,
            "run.stop" => self.stop()?,
            "run.pause" => {
                let p = a["paused"].as_bool().unwrap_or(true);
                self.db().set_state("paused", if p { "1" } else { "0" })?;
                self.st().paused = p;
            }
            "settings.save" => self.save_settings(a)?,
            "tools.check" => {
                self.spawn(|e| async move { e.check_tools().await });
            }
            "tools.install" => self.install(text(a, "id").into())?,
            "openpost.local" => self.start_local()?,
            "openpost.login" => self.login()?,
            "openpost.cancel" => self.st().conn.login = "off",
            "openpost.refresh" => {
                self.api()?;
                self.spawn(|e| async move { e.refresh_accounts().await });
            }
            "openpost.logout" => {
                {
                    let mut s = self.st();
                    s.token = None;
                    s.conn = Conn::default();
                }
                secrets::delete(secrets::OPENPOST_TOKEN)?;
            }
            "clip.manual" => {
                let at = media::parse_timestamp(text(a, "at")).context("tulis timestamp seperti 1:23:45")?;
                let path = local_path(text(a, "path"));
                if !path.is_file() {
                    bail!("pilih berkas video dulu");
                }
                let r = ManualRequest {
                    path, at, transcript: Some(text(a, "transcript")).filter(|t| !t.is_empty()).map(local_path),
                    hook: text(a, "hook").into(), title: text(a, "title").into(),
                };
                self.begin("manual", "Membuat klip manual", move |e| async move {
                    pipeline::manual(&e.ctx(), &r).await?;
                    Ok(Some("Klip manual selesai diekspor".into()))
                })?;
            }
            "clip.post" => return ok(&self.post_clip(id(a)?)?),
            "clip.copy" => self.set_copy(a)?,
            "publication.retry" => {
                if !self.db().requeue_publication(text(a, "id"))? {
                    bail!("publikasi ini tidak perlu dicoba lagi");
                }
            }
            "history.import" => {
                let r = import::import(&self.db(), &local_path(text(a, "path")))?;
                return ok(&format!("{} sumber dan {} publikasi baru diimpor", r.sources, r.publications));
            }
            "anim.create" => {
                let idea = text(a, "idea");
                if idea.chars().count() < 5 {
                    bail!("tulis idenya dulu");
                }
                let st = Some(text(a, "style")).filter(|s| !s.is_empty());
                if let Some(s) = st {
                    anim::style(s)?;
                }
                let aid = self.db().create_animation(idea, st, num("scenes").clamp(1.0, 12.0) as usize)?;
                self.anim_write(aid, None)?;
                return Ok(json!({"id":aid}));
            }
            "anim.blank" => {
                let st = anim::style(Some(text(a, "style")).filter(|s| !s.is_empty()).unwrap_or("graph"))?;
                let scene = anim::Scene { style: st.id.into(), narration: String::new(), visual: String::new(), spec: serde_json::from_str(st.spec)?, custom: false };
                let idea = Some(text(a, "idea")).filter(|s| !s.is_empty()).unwrap_or("Naskah sendiri");
                let sc = anim::Script { title: idea.chars().take(70).collect(), scenes: vec![scene], ..Default::default() };
                let db = self.db();
                let aid = db.create_animation(idea, None, 1)?;
                db.set_animation(aid, "review", Some(&sc), None, None)?;
                return Ok(json!({"id":aid}));
            }
            "anim.revise" => {
                let f = text(a, "feedback");
                if f.is_empty() {
                    bail!("tulis bagian yang ingin diubah");
                }
                self.anim_write(id(a)?, Some(f.into()))?;
            }
            "anim.save" => {
                let mut s: anim::Script = serde_json::from_value(a["script"].clone()).context("naskah tidak valid")?;
                for x in &mut s.scenes {
                    x.spec = anim::clean_spec(anim::style(&x.style)?, &x.spec);
                }
                anim::validate(&s)?;
                self.db().set_animation(id(a)?, "review", Some(&s), None, None)?;
            }
            "anim.render" => self.anim_render(id(a)?)?,
            "editor.get" => return Ok(Self::editor_json(&self.st())),
            "editor.new" => return self.open_editor(Doc::default(), None, String::new()),
            "editor.open" => {
                let clip = id(a)?;
                let (doc, title) = {
                    let db = self.db();
                    (db.clip_doc(clip)?.context("klip ini tidak bisa dibuka di editor")?, db.clip(clip)?.and_then(|c| c.title).unwrap_or_default())
                };
                return self.open_editor(doc, Some(clip), title);
            }
            "editor.split" => {
                let (i, t) = (item()?, num("t"));
                return self.edit(|d| d.split(i, t));
            }
            "editor.delete" => {
                let i = item()?;
                return self.edit(|d| d.delete(i));
            }
            "editor.trim" => {
                let (i, t) = (item()?, num("t"));
                return self.edit(|d| d.trim(i, a["left"].as_bool().unwrap_or(false), t));
            }
            "editor.move" => {
                let (i, t) = (item()?, num("t"));
                return self.edit(|d| d.move_to(i, t));
            }
            "editor.detach" => {
                let i = item()?;
                return self.edit(|d| d.detach_audio(i));
            }
            "editor.set" => {
                let i = item()?;
                return self.edit(|d| d.set(i, &a["props"]));
            }
            "editor.text" => {
                let t = num("t");
                return self.edit(|d| {
                    Ok(d.push_text(TextItem::new("Teks baru", t, 3.0, 92.0, 0.5)))
                });
            }
            "editor.undo" | "editor.redo" => {
                let mut s = self.st();
                if name == "editor.undo" { s.editor.undo() } else { s.editor.redo() }
                s.editor_rev += 1;
                self.save_editor(&s)?;
                return Ok(Self::editor_json(&s));
            }
            "editor.duplicate" => {
                let i = item()?;
                return self.edit(|d| d.duplicate(i));
            }
            "editor.all" => {
                let i = item()?;
                return self.edit(|d| d.apply_to_all(i, a["transition"].as_bool().unwrap_or(false)));
            }
            "editor.canvas" => {
                let c = (num("w") as u32, num("h") as u32);
                if !editor::CANVAS.contains(&c) {
                    bail!("ukuran kanvas tidak didukung");
                }
                return self.edit(|d| {
                    (d.w, d.h) = c;
                    Ok(())
                });
            }
            "editor.marker" => {
                let t = editor::snap(num("t"));
                return self.edit(|d| {
                    let n = d.markers.len();
                    d.markers.retain(|m| (m - t).abs() > 0.05);
                    if n == d.markers.len() {
                        d.markers.push(t);
                    }
                    Ok(())
                });
            }
            "editor.clear_markers" => {
                return self.edit(|d| {
                    d.markers.clear();
                    Ok(())
                });
            }
            "editor.overlay" => self.overlay(a)?,
            "editor.shape" => {
                let (i, c) = (item()?, text(a, "color").to_string());
                let s = self.settings();
                return self.edit(|d| {
                    d.set(i, &json!({"color":c}))?;
                    let o = d.overlay.iter_mut().find(|o| o.id == i && !o.shape.is_empty()).context("pilih bentuk dulu")?;
                    o.src = fx::shape_png(&s, &o.shape, &o.color)?.0.to_string_lossy().into_owned();
                    Ok(())
                });
            }
            "editor.captions" => {
                let t = media::load_transcript(&local_path(text(a, "path")))?;
                return self.edit(|d| {
                    let end = d.duration();
                    Self::captions(d, t.cues.iter().filter(|c| c.start < end).map(|c| (c.start, c.end.min(end), c.text.clone())).collect());
                    Ok(())
                });
            }
            "editor.caption_style" => {
                return self.edit(|d| {
                    let ids: Vec<u32> = d.text.iter().filter(|t| t.style.caption).map(|t| t.id).collect();
                    if ids.is_empty() {
                        bail!("belum ada subtitle");
                    }
                    let mut p = a["props"].clone();
                    if let Some(m) = p.as_object_mut() {
                        m.remove("text");
                    }
                    ids.into_iter().try_for_each(|i| d.set(i, &p))
                });
            }
            "editor.export_srt" => {
                let doc = self.st().editor.doc.clone();
                let s = self.settings();
                let ts = |t: f64| {
                    let ms = (t * 1000.0).round() as u64;
                    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
                };
                let mut c: Vec<&TextItem> = doc.text.iter().filter(|t| t.style.caption).collect();
                if c.is_empty() {
                    bail!("belum ada subtitle");
                }
                c.sort_by(|a, b| a.start.total_cmp(&b.start));
                let body: String = c.iter().enumerate().map(|(i, t)| format!("{}\n{} --> {}\n{}\n\n", i + 1, ts(t.start), ts(t.start + t.dur), t.text)).collect();
                let out = pipeline::output_path(&s, "subtitle", Utc::now().timestamp()).with_extension("srt");
                std::fs::write(&out, body)?;
                return ok(&format!("Tersimpan: {}", out.display()));
            }
            "editor.scenes" | "editor.silence" | "editor.beats" | "editor.freeze" | "editor.save_frame" | "editor.transcribe" => self.editor_task(name, a)?,
            "editor.baked" => return self.baked(item()?),
            "photo.process" => {
                let adj: photo::Adjust = serde_json::from_value(a["adjust"].clone()).unwrap_or_default();
                let (p, w, h) = photo::process(&self.settings(), &local_path(text(a, "src")), &adj, if num("max") > 0.0 { num("max") as u32 } else { 2400 })?;
                return Ok(json!({"path":p,"w":w,"h":h}));
            }
            "photo.save" => {
                let doc = a["doc"].to_string();
                let title = Some(text(a, "title")).filter(|t| !t.is_empty()).unwrap_or("Tanpa judul");
                let i = self.db().save_design(a["id"].as_i64(), title, &doc, a["thumb"].as_str(), a["template"].as_bool().unwrap_or(false))?;
                return Ok(json!({"id":i}));
            }
            "photo.open" => {
                let (t, d, tpl): (String, String, bool) =
                    self.db().conn.query_row("SELECT title,doc_json,template FROM designs WHERE id=?1", [id(a)?], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).context("desain tidak ditemukan")?;
                return Ok(json!({"title":t,"doc":serde_json::from_str::<Value>(&d)?,"template":tpl}));
            }
            "photo.delete" => {
                self.db().conn.execute("DELETE FROM designs WHERE id=?1", [id(a)?])?;
            }
            "photo.temp" => {
                let d = self.settings().work_dir.join("ekspor-foto");
                std::fs::create_dir_all(&d)?;
                return Ok(json!(std::path::absolute(d)?));
            }
            "photo.export" => {
                let pages: Vec<PathBuf> = a["pages"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).map(local_path).collect();
                let (title, format, delay) = (text(a, "title").to_string(), text(a, "format").to_string(), num("delay"));
                let s = self.settings();
                self.prepare("Ekspor foto gagal", move |_| async move {
                    let f = photo::export(&s, &pages, &title, &format, delay).await?;
                    Ok(Some(format!("Tersimpan: {}{}", f[0].display(), if f.len() > 1 { format!(" dan {} lainnya", f.len() - 1) } else { String::new() })))
                });
            }
            "file.exists" => return Ok(json!(local_path(text(a, "path")).is_file())),
            "file.path" => return Ok(json!(local_path(text(a, "path")))),
            "catalog" => return Ok(snapshot::catalog()),
            "editor.add" => self.add_media(local_path(text(a, "path")), num("t"))?,
            "editor.thumbs" => return Ok(self.thumbs(text(a, "src"))),
            "editor.preview" => self.preview()?,
            "editor.wave" => return Ok(self.wave(text(a, "src"))),
            "editor.export" => self.export(text(a, "title").into(), text(a, "format").into())?,
            "styles" => return Ok(snapshot::styles()),
            _ => bail!("perintah tidak dikenal: {name}"),
        }
        Ok(Value::Null)
    }

    /// Tunggu sampai pekerjaan produksi selesai (dipakai CLI).
    pub fn wait_idle(&self) {
        while self.st().job.is_some() {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_replaces_leaves_and_account_map() {
        let mut a = json!({"x":{"y":1,"z":2},"openpost_accounts":{"youtube":"a","facebook":"b"},"l":[1,2]});
        merge(&mut a, &json!({"x":{"y":5},"openpost_accounts":{"youtube":"c"},"l":[3]}));
        assert_eq!(a, json!({"x":{"y":5,"z":2},"openpost_accounts":{"youtube":"c"},"l":[3]}));
    }

    #[test]
    fn paths_from_file_dialog() {
        #[cfg(unix)]
        assert_eq!(local_path("file:///tmp/a%20b.mp4"), PathBuf::from("/tmp/a b.mp4"));
        assert_eq!(local_path("/x/y.mp4"), PathBuf::from("/x/y.mp4"));
    }
}
