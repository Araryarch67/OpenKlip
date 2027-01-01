//! Mesin posting OpenKlip sendiri: YouTube, Facebook, dan Instagram langsung lewat API resminya, tanpa server perantara.
//!
//! Kunci dan token hanya ada di penyimpanan kredensial sistem. Penanda unggahan disimpan sebelum satu byte pun dikirim,
//! jadi unggahan yang terputus dilanjutkan atau dicocokkan dulu, tidak pernah dikirim ulang begitu saja.

use crate::config::Settings;
use crate::db::{AccountRow, ClipRow, PubUpdate, PublicationRow};
use crate::model::PublicationStatus as S;
use crate::openpost::{enc, mime};
use crate::publish::{ACTIVE, MAX_ATTEMPTS, SharedDb};
use crate::secrets;
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Duration, Utc};
use reqwest::{Body, Client, Response, Url, header};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration as Span;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

const GRAPH: &str = "v27.0";
const GOOGLE_APP: &str = "aplikasi-google";
const META_APP: &str = "aplikasi-meta";
/// Meta mencocokkan alamat kembali, jadi portnya tetap.
const META_PORT: u16 = 8737;
const GOOGLE_SCOPES: &str = "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/youtube.readonly";
const FB_SCOPES: &str = "pages_show_list,pages_read_engagement,pages_manage_posts,business_management";
/// Unggah video dari komputer ke Instagram hanya dibuka Meta untuk login Facebook, bukan login Instagram.
const IG_SCOPES: &str = "pages_show_list,pages_read_engagement,instagram_basic,instagram_content_publish,business_management";
/// Post teks dan foto Facebook tidak punya penanda sesi, jadi hanya boleh dikirim sekali.
const ONCE: &str = "sekali";
const RECONNECT: &str = "Sambungkan ulang akun ini di Pengaturan, bagian Posting";

/// Akun yang dilayani mesin ini.
pub fn is_own(account: &str) -> bool {
    ["yt:", "fb:", "ig:"].iter().any(|p| account.starts_with(p))
}

#[derive(Debug, thiserror::Error)]
pub enum Fail {
    /// Hasilnya belum diketahui atau terputus: cocokkan lagi, jangan kirim dari awal.
    #[error("Koneksi terputus: {0}")]
    Net(String),
    #[error("{0}")]
    Quota(String),
    #[error("{0}")]
    Auth(String),
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Reject(String),
    /// Tidak bisa dipastikan otomatis.
    #[error("{0}")]
    Unsure(String),
}

type R<T> = std::result::Result<T, Fail>;

impl From<reqwest::Error> for Fail {
    fn from(e: reqwest::Error) -> Self {
        // Alamat dibuang karena bisa memuat token.
        Fail::Net(e.without_url().to_string())
    }
}

fn reject(e: impl std::fmt::Display) -> Fail {
    Fail::Reject(e.to_string())
}

#[derive(Clone)]
pub struct Hosts {
    pub google_auth: String,
    pub google_token: String,
    pub youtube: String,
    pub dialog: String,
    pub graph: String,
    pub rupload: String,
}

impl Default for Hosts {
    fn default() -> Self {
        #[cfg(debug_assertions)]
        if let Ok(b) = std::env::var("OPENKLIP_UJI_PLATFORM") {
            return Hosts::fake(&b);
        }
        Hosts {
            google_auth: "https://accounts.google.com".into(),
            google_token: "https://oauth2.googleapis.com".into(),
            youtube: "https://www.googleapis.com".into(),
            dialog: "https://www.facebook.com".into(),
            graph: "https://graph.facebook.com".into(),
            rupload: "https://rupload.facebook.com".into(),
        }
    }
}

impl Hosts {
    /// Semua alamat ke satu server tiruan.
    pub fn fake(base: &str) -> Hosts {
        let b = base.trim_end_matches('/').to_string();
        Hosts { google_auth: b.clone(), google_token: b.clone(), youtube: b.clone(), dialog: b.clone(), graph: b.clone(), rupload: b }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct App {
    id: String,
    #[serde(default)]
    secret: String,
    /// Proyek Google Cloud pemilik klien, supaya halaman Google terbuka di proyek yang benar.
    #[serde(default)]
    project: String,
}

/// Berkas klien yang baru diunduh dari Google, dicari di `dir`. Yang terbaru didahulukan.
/// `used`: ID klien yang sudah dipakai akun lain, jadi berkasnya dilewati.
pub fn find_google_file(dir: &Path, used: &[String]) -> Option<std::path::PathBuf> {
    let day = Span::from_secs(24 * 3600);
    let mut found: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| {
        let (p, m) = (e.path(), e.metadata().ok()?);
        let at = m.modified().ok()?;
        let fresh = at.elapsed().map_or(true, |x| x < day);
        let ok = m.is_file() && m.len() < 20_000 && fresh && p.extension().is_some_and(|x| x == "json") && google_client(&std::fs::read_to_string(&p).ok()?).is_ok_and(|a| !used.contains(&a.id));
        ok.then_some((at, p))
    }).collect();
    found.sort();
    found.pop().map(|x| x.1)
}

/// Baca berkas klien OAuth yang diunduh dari Google Cloud.
fn google_client(raw: &str) -> Result<App> {
    let v: Value = serde_json::from_str(raw).context("berkas ini bukan JSON dari Google Cloud")?;
    if v["web"].is_object() {
        bail!("ini klien jenis Aplikasi web. Buat klien baru dengan jenis Aplikasi desktop, lalu pilih berkasnya.");
    }
    let c = &v["installed"];
    let id = c["client_id"].as_str().unwrap_or("").trim();
    if !id.ends_with(".apps.googleusercontent.com") {
        bail!("berkas ini bukan klien OAuth Aplikasi desktop dari Google Cloud");
    }
    Ok(App { id: id.into(), secret: c["client_secret"].as_str().unwrap_or("").into(), project: c["project_id"].as_str().unwrap_or("").into() })
}

#[derive(Default)]
struct Cache {
    secrets: HashMap<String, String>,
    access: HashMap<String, (String, DateTime<Utc>)>,
}

pub struct Hub {
    http: Client,
    hosts: Hosts,
    cache: Mutex<Cache>,
    /// Yang sedang diunggah: ID publikasi → byte terkirim dan ukuran penuhnya.
    sending: Mutex<HashMap<String, (Arc<AtomicU64>, u64)>>,
    /// Satu video dirapikan dalam satu waktu, supaya komputer tetap ringan dan hasilnya tidak ditulis dua kali.
    tidying: tokio::sync::Mutex<()>,
}

/// Menghapus catatan kemajuan saat unggahan selesai, gagal, atau dibatalkan.
struct Sending<'a>(&'a Hub, String);

impl Drop for Sending<'_> {
    fn drop(&mut self) {
        self.0.sending.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
    }
}

/// Proses masuk yang menunggu persetujuan pengguna di browser.
pub struct Login {
    pub url: String,
    platform: &'static str,
    state: String,
    verifier: String,
    redirect: String,
    app: App,
    listener: std::net::TcpListener,
}

pub struct NewAccount {
    pub id: String,
    pub platform: &'static str,
    pub name: String,
    pub followers: Option<i64>,
    token: String,
}

fn random() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

fn b64url(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            o.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    o
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn count(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok())
}

impl Hub {
    pub fn new(hosts: Hosts) -> Result<Hub> {
        let http = Client::builder()
            .user_agent(concat!("OpenKlip/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Span::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Hub { http, hosts, cache: Default::default(), sending: Default::default(), tidying: Default::default() })
    }

    /// Persen unggahan yang sedang berjalan, per ID publikasi.
    pub fn uploads(&self) -> Value {
        let m = self.sending.lock().unwrap_or_else(|e| e.into_inner());
        Value::Object(m.iter().map(|(k, (n, all))| (k.clone(), json!((n.load(Ordering::Relaxed) * 100 / (*all).max(1)).min(100)))).collect())
    }

    /// Isi berkas mulai dari `offset`, sambil mencatat berapa yang sudah terkirim.
    async fn stream(&self, publication: &str, p: &Path, offset: u64) -> R<(Body, Sending<'_>)> {
        let n = Arc::new(AtomicU64::new(offset));
        self.sending.lock().unwrap_or_else(|e| e.into_inner()).insert(publication.into(), (n.clone(), file_size(p)?));
        let guard = Sending(self, publication.into());
        let mut f = tokio::fs::File::open(p).await.map_err(reject)?;
        f.seek(SeekFrom::Start(offset)).await.map_err(reject)?;
        let f = tokio_util::io::InspectReader::new(f, move |b| { n.fetch_add(b.len() as u64, Ordering::Relaxed); });
        Ok((Body::wrap_stream(tokio_util::io::ReaderStream::with_capacity(f, 256 * 1024)), guard))
    }

    async fn secret(&self, name: &str) -> Result<Option<String>> {
        if let Some(v) = self.cache.lock().unwrap().secrets.get(name) {
            return Ok(Some(v.clone()));
        }
        let n = name.to_string();
        let v = tokio::task::spawn_blocking(move || secrets::get(&n)).await??;
        if let Some(v) = &v {
            self.cache.lock().unwrap().secrets.insert(name.into(), v.clone());
        }
        Ok(v)
    }

    async fn keep(&self, name: &str, value: &str) -> Result<()> {
        let (n, v) = (name.to_string(), value.to_string());
        tokio::task::spawn_blocking(move || secrets::set(&n, &v)).await??;
        self.cache.lock().unwrap().secrets.insert(name.into(), value.into());
        Ok(())
    }

    async fn app(&self, google: bool) -> Result<Option<App>> {
        if let Some(s) = self.secret(if google { GOOGLE_APP } else { META_APP }).await? {
            return Ok(serde_json::from_str(&s).ok());
        }
        // Pembuat rilis bisa menyertakan klien Google miliknya, supaya pengguna tinggal masuk.
        let built_in = google.then_some(()).and(option_env!("OPENKLIP_GOOGLE_CLIENT_ID")).filter(|x| !x.is_empty());
        Ok(built_in.map(|id| App { id: id.into(), secret: option_env!("OPENKLIP_GOOGLE_CLIENT_SECRET").unwrap_or("").into(), project: String::new() }))
    }

    /// (Google siap, Meta siap, proyek Google Cloud)
    pub async fn ready(&self) -> Result<(bool, bool, String)> {
        let g = self.app(true).await?;
        Ok((g.is_some(), self.app(false).await?.is_some(), g.map(|a| a.project).unwrap_or_default()))
    }

    /// Kunci Google milik satu akun. Kunci mode Personal hanya berlaku untuk akun Google pembuatnya,
    /// jadi tiap akun mengingat kuncinya sendiri; akun lama yang belum punya memakai kunci bersama.
    async fn app_of(&self, account: &str) -> Result<Option<App>> {
        match self.secret(&format!("kunci-{account}")).await? {
            Some(s) => Ok(serde_json::from_str(&s).ok()),
            None => self.app(true).await,
        }
    }

    /// ID klien Google yang sedang dipakai akun-akun ini.
    pub async fn google_used(&self, accounts: &[String]) -> Result<Vec<String>> {
        let mut out = vec![];
        for a in accounts {
            out.extend(self.app_of(a).await?.map(|x| x.id));
        }
        Ok(out)
    }

    /// Pakai kunci dari berkas ini untuk akun berikutnya. `accounts` yang sudah tersambung tetap memakai kuncinya sendiri.
    /// `new`: berkasnya harus kunci lain, karena dipakai untuk akun Google yang berbeda.
    pub async fn set_google_app(&self, file: &Path, accounts: &[String], new: bool) -> Result<()> {
        if std::fs::metadata(file).context("berkas tidak ditemukan")?.len() > 100_000 {
            bail!("berkas ini bukan klien OAuth dari Google Cloud");
        }
        let a = google_client(&std::fs::read_to_string(file).context("berkas ini bukan JSON dari Google Cloud")?)?;
        if new && self.google_used(accounts).await?.contains(&a.id) {
            bail!("kunci ini milik akun yang sudah tersambung. Ganti dulu akun Google di halaman itu, lalu buat kunci baru.");
        }
        for x in accounts {
            let name = format!("kunci-{x}");
            if self.secret(&name).await?.is_none() && let Some(old) = self.app(true).await? {
                self.keep(&name, &serde_json::to_string(&old)?).await?;
            }
        }
        self.keep(GOOGLE_APP, &serde_json::to_string(&a)?).await
    }

    pub async fn set_meta_app(&self, id: &str, secret: &str) -> Result<()> {
        let (id, secret) = (id.trim(), secret.trim());
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            bail!("ID aplikasi Meta berisi angka saja");
        }
        if secret.len() < 16 || !secret.chars().all(|c| c.is_ascii_alphanumeric()) {
            bail!("kunci rahasia aplikasi Meta belum lengkap");
        }
        self.keep(META_APP, &serde_json::to_string(&App { id: id.into(), secret: secret.into(), project: String::new() })?).await
    }

    // ---------- masuk ----------

    /// Siapkan alamat masuk. Peramban kembali ke komputer ini, bukan ke server lain.
    /// `like`: masuk dengan kunci milik akun ini (menyambung ulang, atau channel lain di akun Google yang sama).
    pub async fn begin(&self, platform: &'static str, like: Option<&str>) -> Result<Login> {
        let google = platform == "youtube";
        let app = match like.filter(|_| google) {
            Some(a) => self.app_of(a).await?,
            None => self.app(google).await?,
        }.context(if google {
            "pilih dulu berkas klien Google di Pengaturan, bagian Posting"
        } else {
            "isi dulu aplikasi Meta di Pengaturan, bagian Posting"
        })?;
        let port = if google { 0 } else { META_PORT };
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).with_context(|| format!("port {port} sedang dipakai program lain"))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let (state, verifier) = (random(), random());
        let (redirect, url);
        if google {
            redirect = format!("http://127.0.0.1:{port}");
            url = format!(
                "{}/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&state={state}&code_challenge={}&code_challenge_method=S256&access_type=offline&prompt=consent%20select_account",
                self.hosts.google_auth, enc(&app.id), enc(&redirect), enc(GOOGLE_SCOPES), b64url(&Sha256::digest(verifier.as_bytes()))
            );
        } else {
            redirect = format!("http://localhost:{port}/");
            url = format!(
                "{}/{GRAPH}/dialog/oauth?client_id={}&redirect_uri={}&response_type=code&scope={}&state={state}",
                self.hosts.dialog, enc(&app.id), enc(&redirect), enc(if platform == "instagram" { IG_SCOPES } else { FB_SCOPES })
            );
        }
        Ok(Login { url, platform, state, verifier, redirect, app, listener })
    }

    /// Tunggu persetujuan, tukar kodenya, lalu ambil akun yang bisa dipakai.
    pub async fn finish(&self, l: Login) -> Result<Vec<NewAccount>> {
        let listener = tokio::net::TcpListener::from_std(l.listener)?;
        let code = tokio::time::timeout(Span::from_secs(600), wait_code(listener, &l.state)).await.context("waktu masuk habis, coba lagi")??;
        let google = l.platform == "youtube";
        let app = l.app;
        let r = if google { self.google_accounts(&app, &code, &l.verifier, &l.redirect).await } else { self.meta_accounts(&app, &code, &l.redirect, l.platform).await };
        let list = r?;
        for a in &list {
            if google {
                self.keep(&format!("kunci-{}", a.id), &serde_json::to_string(&app)?).await?;
            }
            self.keep(&format!("akun-{}", a.id), &a.token).await?;
            self.cache.lock().unwrap().access.remove(&a.id);
        }
        Ok(list)
    }

    async fn google_accounts(&self, app: &App, code: &str, verifier: &str, redirect: &str) -> Result<Vec<NewAccount>> {
        let r = self.http.post(format!("{}/token", self.hosts.google_token)).timeout(Span::from_secs(30))
            .form(&[("client_id", app.id.as_str()), ("client_secret", &app.secret), ("code", code), ("code_verifier", verifier), ("grant_type", "authorization_code"), ("redirect_uri", redirect)])
            .send().await.map_err(Fail::from)?;
        let v = google(r).await?;
        if !text(&v["scope"]).contains("youtube.upload") {
            bail!("izin mengunggah video belum dicentang. Sambungkan lagi dan centang semua izin.");
        }
        let access = text(&v["access_token"]);
        let token = v["refresh_token"].as_str().context("Google tidak memberi izin jangka panjang, coba sambungkan lagi")?.to_string();
        let c = google(self.http.get(format!("{}/youtube/v3/channels?part=snippet,statistics&mine=true", self.hosts.youtube)).bearer_auth(&access).timeout(Span::from_secs(30)).send().await.map_err(Fail::from)?).await?;
        let list: Vec<NewAccount> = c["items"].as_array().into_iter().flatten().map(|c| NewAccount {
            id: format!("yt:{}", text(&c["id"])), platform: "youtube", name: text(&c["snippet"]["title"]), followers: count(&c["statistics"]["subscriberCount"]), token: token.clone(),
        }).collect();
        if list.is_empty() {
            bail!("akun Google ini belum punya channel YouTube. Buat channelnya dulu di YouTube.");
        }
        Ok(list)
    }

    async fn meta_accounts(&self, app: &App, code: &str, redirect: &str, platform: &str) -> Result<Vec<NewAccount>> {
        let get = |q: String| async move {
            meta(self.http.get(format!("{}/{GRAPH}/{q}", self.hosts.graph)).timeout(Span::from_secs(30)).send().await.map_err(Fail::from)?).await
        };
        let who = format!("client_id={}&client_secret={}", enc(&app.id), enc(&app.secret));
        let short = get(format!("oauth/access_token?{who}&redirect_uri={}&code={}", enc(redirect), enc(code))).await?;
        let long = get(format!("oauth/access_token?{who}&grant_type=fb_exchange_token&fb_exchange_token={}", enc(&text(&short["access_token"])))).await?;
        let pages = get(format!("me/accounts?limit=100&fields=id,name,access_token,followers_count,instagram_business_account{{id,username,followers_count}}&access_token={}", enc(&text(&long["access_token"])))).await?;
        let mut out = vec![];
        for p in pages["data"].as_array().into_iter().flatten() {
            let Some(token) = p["access_token"].as_str() else { continue };
            if platform == "facebook" {
                out.push(NewAccount { id: format!("fb:{}", text(&p["id"])), platform: "facebook", name: text(&p["name"]), followers: count(&p["followers_count"]), token: token.into() });
                continue;
            }
            let ig = &p["instagram_business_account"];
            if let Some(id) = ig["id"].as_str() {
                out.push(NewAccount { id: format!("ig:{id}"), platform: "instagram", name: text(&ig["username"]), followers: count(&ig["followers_count"]), token: token.into() });
            }
        }
        if out.is_empty() {
            if platform == "instagram" {
                bail!("tidak ada akun Instagram yang diizinkan. Akunnya harus akun profesional (kreator atau bisnis) yang terhubung ke Halaman Facebook, dan dicentang saat menyambungkan.");
            }
            bail!("tidak ada Halaman Facebook yang diizinkan. Akun pribadi tidak bisa diposting lewat API, jadi buat Halaman dulu dan centang saat menyambungkan.");
        }
        Ok(out)
    }

    /// Hapus izin dan token akun dari komputer ini. Izin YouTube juga dicabut di Google.
    pub async fn forget(&self, account: &str) -> Result<()> {
        let (name, key) = (format!("akun-{account}"), format!("kunci-{account}"));
        if account.starts_with("yt:")
            && let Ok(Some(t)) = self.secret(&name).await
        {
            let _ = self.http.post(format!("{}/revoke", self.hosts.google_token)).form(&[("token", t)]).timeout(Span::from_secs(10)).send().await;
        }
        {
            let mut c = self.cache.lock().unwrap();
            c.secrets.remove(&name);
            c.secrets.remove(&key);
            c.access.remove(account);
        }
        tokio::task::spawn_blocking(move || secrets::delete(&name).and(secrets::delete(&key))).await?
    }

    async fn token(&self, account: &str) -> R<String> {
        let saved = self.secret(&format!("akun-{account}")).await.map_err(|e| Fail::Busy(format!("{e:#}")))?.ok_or_else(|| Fail::Auth(RECONNECT.into()))?;
        if !account.starts_with("yt:") {
            return Ok(saved);
        }
        if let Some((t, end)) = self.cache.lock().unwrap().access.get(account)
            && *end > Utc::now()
        {
            return Ok(t.clone());
        }
        let app = self.app_of(account).await.map_err(|e| Fail::Busy(format!("{e:#}")))?.ok_or_else(|| Fail::Auth(RECONNECT.into()))?;
        let r = self.http.post(format!("{}/token", self.hosts.google_token)).timeout(Span::from_secs(30))
            .form(&[("client_id", app.id.as_str()), ("client_secret", &app.secret), ("refresh_token", &saved), ("grant_type", "refresh_token")])
            .send().await?;
        let v = google(r).await?;
        let t = v["access_token"].as_str().ok_or_else(|| Fail::Busy("Google tidak mengirim token".into()))?.to_string();
        // Diperbarui dua menit lebih awal.
        let end = Utc::now() + Duration::seconds(v["expires_in"].as_i64().unwrap_or(3600) - 120);
        self.cache.lock().unwrap().access.insert(account.into(), (t.clone(), end));
        Ok(t)
    }

    /// Panggilan baca YouTube. `path` tanpa alamat dasar.
    pub async fn youtube(&self, account: &str, path: &str) -> R<Value> {
        let t = self.token(account).await?;
        google(self.http.get(format!("{}/youtube/v3/{path}", self.hosts.youtube)).bearer_auth(t).timeout(Span::from_secs(30)).send().await?).await
    }

    pub async fn graph(&self, account: &str, path: &str) -> R<Value> {
        let t = self.token(account).await?;
        let j = if path.contains('?') { '&' } else { '?' };
        meta(self.http.get(format!("{}/{GRAPH}/{path}{j}access_token={}", self.hosts.graph, enc(&t))).timeout(Span::from_secs(30)).send().await?).await
    }

    async fn graph_post(&self, account: &str, path: &str, form: &[(&str, &str)]) -> R<Value> {
        let t = self.token(account).await?;
        let mut f = form.to_vec();
        f.push(("access_token", &t));
        meta(self.http.post(format!("{}/{GRAPH}/{path}", self.hosts.graph)).form(&f).timeout(Span::from_secs(90)).send().await?).await
    }

    /// Kirim isi berkas ke server unggah Meta.
    async fn rupload(&self, publication: &str, account: &str, path: &str, file: &Path, offset: u64) -> R<()> {
        let size = file_size(file)?;
        let t = self.token(account).await?;
        let (body, _sending) = self.stream(publication, file, offset).await?;
        let r = self.http.post(format!("{}/{path}", self.hosts.rupload)).timeout(Span::from_secs(3600))
            .header("Authorization", format!("OAuth {t}")).header("offset", offset).header("file_size", size)
            .header(header::CONTENT_LENGTH, size - offset).body(body)
            .send().await?;
        let v = meta(r).await?;
        if v["success"].as_bool() == Some(false) {
            return Err(Fail::Net("unggahan belum lengkap".into()));
        }
        Ok(())
    }

    /// Angka terbaru sebuah post; `None` bila platformnya tidak menyediakannya untuk izin yang dipakai.
    pub async fn metrics(&self, p: &PublicationRow) -> R<Option<crate::analytics::MetricSample>> {
        let Some(id) = &p.platform_post_id else { return Ok(None) };
        let mut m = crate::analytics::MetricSample { captured_at: Utc::now(), ..Default::default() };
        if p.account.starts_with("yt:") {
            let v = self.youtube(&p.account, &format!("videos?part=statistics&id={}", enc(id))).await?;
            let s = &v["items"][0]["statistics"];
            (m.views, m.likes, m.comments) = (count(&s["viewCount"]), count(&s["likeCount"]), count(&s["commentCount"]));
        } else if p.account.starts_with("ig:") {
            let v = self.graph(&p.account, &format!("{}?fields=like_count,comments_count", enc(id))).await?;
            (m.likes, m.comments) = (count(&v["like_count"]), count(&v["comments_count"]));
        }
        Ok((m.views.is_some() || m.likes.is_some()).then_some(m))
    }
}

async fn wait_code(l: tokio::net::TcpListener, state: &str) -> Result<String> {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Result<String>>(1);
    loop {
        tokio::select! {
            r = rx.recv() => if let Some(r) = r { return r },
            c = l.accept() => {
                let (mut s, _) = c?;
                let (tx, state) = (tx.clone(), state.to_string());
                // Peramban kadang membuka sambungan kosong; yang itu tidak boleh menahan yang asli.
                tokio::spawn(async move {
                    let mut b = vec![0u8; 16384];
                    let mut n = 0;
                    while n < b.len() && !b[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                        match tokio::time::timeout(Span::from_secs(10), s.read(&mut b[n..])).await {
                            Ok(Ok(k)) if k > 0 => n += k,
                            _ => return,
                        }
                    }
                    let head = String::from_utf8_lossy(&b[..n]).to_string();
                    let path = head.split(' ').nth(1).unwrap_or("/");
                    let q: HashMap<String, String> = Url::parse(&format!("http://localhost{path}")).map(|u| u.query_pairs().into_owned().collect()).unwrap_or_default();
                    let ours = head.starts_with("GET ") && q.get("state") == Some(&state);
                    let (code, msg, r) = if !ours {
                        (404, "Halaman ini tidak dikenali.", None)
                    } else if let Some(c) = q.get("code") {
                        ("200".parse().unwrap(), "Izin diterima. Kembali ke OpenKlip, halaman ini boleh ditutup.", Some(Ok(c.clone())))
                    } else {
                        (200, "Izin tidak diberikan. Kembali ke OpenKlip untuk mencoba lagi.", Some(Err(anyhow::anyhow!("izin tidak diberikan"))))
                    };
                    let html = format!("<!doctype html><html lang=id><meta charset=utf-8><title>OpenKlip</title><body style=\"font:18px system-ui;background:#120f0d;color:#f4efea;display:grid;place-items:center;height:90vh\"><p>{msg}</p>");
                    let _ = s.write_all(format!("HTTP/1.1 {code} OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{html}", html.len()).as_bytes()).await;
                    let _ = s.shutdown().await;
                    if let Some(r) = r {
                        let _ = tx.send(r).await;
                    }
                });
            }
        }
    }
}

fn file_size(p: &Path) -> R<u64> {
    std::fs::metadata(p).map(|m| m.len()).map_err(|_| Fail::Reject(format!("Berkas tidak ditemukan: {}", p.display())))
}

async fn json_of(r: Response) -> R<Value> {
    let t = r.text().await?;
    Ok(serde_json::from_str(&t).unwrap_or(Value::Null))
}

async fn google(r: Response) -> R<Value> {
    let st = r.status().as_u16();
    let v = json_of(r).await?;
    if (200..300).contains(&st) { Ok(v) } else { Err(google_fail(st, &v)) }
}

pub fn google_fail(st: u16, v: &Value) -> Fail {
    let oauth = v["error"].as_str().unwrap_or("");
    let why = v["error"]["errors"][0]["reason"].as_str().unwrap_or(oauth).to_string();
    let msg = v["error"]["message"].as_str().or(v["error_description"].as_str()).unwrap_or("").to_string();
    match why.as_str() {
        "quotaExceeded" | "dailyLimitExceeded" => return Fail::Quota("Jatah harian aplikasi Google habis. Terisi lagi tengah malam waktu Pasifik.".into()),
        "uploadLimitExceeded" => return Fail::Quota("YouTube membatasi jumlah unggahan channel ini untuk sementara".into()),
        "rateLimitExceeded" | "userRateLimitExceeded" => return Fail::Quota("YouTube meminta jeda sebentar".into()),
        "invalid_grant" => return Fail::Auth(format!("Izin YouTube sudah berakhir. {RECONNECT}.")),
        "invalid_client" => return Fail::Auth("Google menolak berkas klien. Pilih lagi berkas kliennya di Pengaturan, bagian Posting.".into()),
        "youtubeSignupRequired" => return Fail::Reject("Akun Google ini belum punya channel YouTube".into()),
        "accessNotConfigured" => return Fail::Reject("YouTube Data API v3 belum menyala. Pencet Enable di halaman Google, tunggu satu menit, lalu coba lagi".into()),
        "invalidTitle" => return Fail::Reject("YouTube menolak judulnya. Ubah judul klip lalu coba lagi.".into()),
        _ => {}
    }
    let full = if msg.is_empty() { format!("Google menjawab {st}") } else { format!("Google menjawab {st}: {msg}") };
    match st {
        401 => Fail::Auth(format!("Izin YouTube sudah berakhir. {RECONNECT}.")),
        429 => Fail::Quota(full),
        500.. => Fail::Busy(full),
        _ => Fail::Reject(full),
    }
}

async fn meta(r: Response) -> R<Value> {
    let st = r.status().as_u16();
    let v = json_of(r).await?;
    if (200..300).contains(&st) && v["error"].is_null() { Ok(v) } else { Err(meta_fail(st, &v)) }
}

pub fn meta_fail(st: u16, v: &Value) -> Fail {
    let e = &v["error"];
    let msg = e["error_user_msg"].as_str().or(e["message"].as_str()).or(v["debug_info"]["message"].as_str()).unwrap_or("");
    let full = if msg.is_empty() { format!("Meta menjawab {st}") } else { format!("Meta menjawab {st}: {msg}") };
    match (e["code"].as_i64().unwrap_or(0), e["error_subcode"].as_i64().unwrap_or(0)) {
        (_, 2207042) => Fail::Quota("Jatah posting harian Instagram habis".into()),
        (4 | 17 | 32 | 613, _) => Fail::Quota("Meta membatasi jumlah permintaan untuk sementara".into()),
        (190 | 102, _) => Fail::Auth(format!("Izin Meta sudah berakhir. {RECONNECT}.")),
        (10 | 200..=299, _) => Fail::Reject(format!("{full}. Sambungkan ulang dan centang semua izin.")),
        _ if st == 429 => Fail::Quota(full),
        _ if st >= 500 || e["is_transient"].as_bool() == Some(true) => Fail::Busy(full),
        _ => Fail::Reject(full),
    }
}

/// Isi yang dikirim, dari klip otomatis maupun post yang ditulis sendiri.
struct Item {
    title: String,
    text: String,
    tags: Vec<String>,
    files: Vec<PathBuf>,
    privacy: String,
    long: bool,
    /// Ditulis sendiri oleh pengguna: teksnya dipakai apa adanya.
    own: bool,
    kids: bool,
    thumb: Option<PathBuf>,
}

fn cut(s: &str, chars: usize, bytes: usize) -> String {
    let mut o = String::new();
    for c in s.chars().take(chars) {
        if o.len() + c.len_utf8() > bytes {
            break;
        }
        o.push(c);
    }
    o
}

fn is_video(p: &Path) -> bool {
    mime(p).starts_with("video/")
}

fn item(c: &ClipRow, s: &Settings) -> Item {
    let plan: Value = c.plan_json.as_deref().and_then(|p| serde_json::from_str(p).ok()).unwrap_or_default();
    let post = c.kind == "post";
    let files = if post {
        plan["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(PathBuf::from).collect()
    } else {
        c.output_path.iter().map(PathBuf::from).collect()
    };
    Item {
        title: c.title.clone().unwrap_or_else(|| "Klip".into()),
        text: c.description.clone().unwrap_or_default(),
        tags: if post {
            c.description.as_deref().unwrap_or("").split_whitespace().filter(|w| w.len() > 1 && w.starts_with('#')).map(String::from).collect()
        } else {
            c.hashtags.as_deref().unwrap_or("").split_whitespace().map(String::from).collect()
        },
        files,
        privacy: plan["privacy"].as_str().filter(|p| !p.is_empty()).unwrap_or(&s.youtube_privacy).into(),
        long: plan["kind"].as_str() == Some("video"),
        own: post,
        kids: plan["kids"].as_bool().unwrap_or(false),
        thumb: plan["thumbnail"].as_str().map(PathBuf::from),
    }
}

impl Item {
    fn caption(&self, post: bool) -> String {
        if post { self.text.clone() } else { format!("{}\n\n{}\n\n{}", self.title, self.text, self.tags.join(" ")).trim().into() }
    }
}

pub struct Poster<'a> {
    pub db: &'a SharedDb,
    pub settings: &'a Settings,
    pub hub: &'a Hub,
}

fn upd(status: S, msg: impl Into<String>) -> PubUpdate {
    PubUpdate::new(status, msg)
}

fn soon(s: i64) -> Option<DateTime<Utc>> {
    Some(Utc::now() + Duration::seconds(s))
}

impl Poster<'_> {
    fn save(&self, id: &str, u: PubUpdate) -> R<()> {
        self.db.lock().unwrap().update_publication(id, &u).map(|_| ()).map_err(|e| Fail::Busy(format!("{e:#}")))
    }

    /// Proses tugas yang sudah waktunya. Tiap platform berjalan sendiri dan tidak saling menunggu.
    pub async fn tick(&self) -> Result<()> {
        let now = Utc::now();
        let due: Vec<PublicationRow> = self.db.lock().unwrap().publications_with_status(ACTIVE)?.into_iter()
            .filter(|p| is_own(&p.account) && (p.by_user || self.settings.publishing_enabled) && p.retry_at.is_none_or(|t| t <= now))
            .collect();
        let of = |pf: &'static str| {
            let l: Vec<&PublicationRow> = due.iter().filter(|p| p.platform == pf).collect();
            async move {
                for p in l {
                    match crate::pace::held(&self.db.lock().unwrap(), self.settings, p) {
                        Ok(true) => continue,
                        Ok(false) => {}
                        Err(e) => tracing::error!("jatah posting {}: {e:#}", p.id),
                    }
                    if let Err(e) = self.step(p).await {
                        tracing::error!("publikasi {}: {e:#}", p.id);
                    }
                }
            }
        };
        tokio::join!(of("youtube"), of("facebook"), of("instagram"));
        Ok(())
    }

    async fn step(&self, p: &PublicationRow) -> Result<()> {
        let (clip, account) = {
            let db = self.db.lock().unwrap();
            (db.clip(p.clip_id)?.context("klip tidak ditemukan")?, db.account(&p.account)?)
        };
        let mut it = item(&clip, self.settings);
        if p.platform == "youtube" && !it.long {
            // YouTube menentukannya dari berkasnya sendiri: tegak atau kotak dan paling lama 3 menit = Shorts.
            if let Some(f) = it.files.iter().find(|f| f.is_file())
                && let Ok(m) = crate::render::probe(self.settings, f).await
            {
                it.long = crate::upload::regular(&m);
            }
        }
        if it.long {
            it.tags.retain(|t| !t.eq_ignore_ascii_case("#shorts"));
        }
        let r = match account {
            None => Err(Fail::Reject("Akunnya sudah diputus dari OpenKlip".into())),
            Some(a) if !a.active => Err(Fail::Auth(a.error.unwrap_or_else(|| RECONNECT.into()))),
            Some(a) => match p.platform.as_str() {
                "youtube" => self.youtube(p, &it, &a).await,
                "facebook" => self.facebook(p, &it, clip.kind == "post").await,
                _ => self.instagram(p, &it, clip.kind == "post").await,
            },
        };
        let Err(e) = r else {
            // Salinan rapi dibuang setelah semua tujuan terbit.
            let db = self.db.lock().unwrap();
            if db.publications_for_clip(p.clip_id)?.iter().all(|x| x.status == S::Published.code()) {
                crate::upload::forget_tidy(self.settings, p.clip_id);
            }
            return Ok(());
        };
        if let Fail::Auth(m) = &e {
            self.db.lock().unwrap().account_error(&p.account, m)?;
            self.hub.cache.lock().unwrap().access.remove(&p.account);
        }
        // Dibaca ulang: penanda unggahan mungkin sudah tersimpan di langkah ini.
        let cur = self.db.lock().unwrap().publication(&p.id)?.context("publikasi tidak ditemukan")?;
        let u = classify(&e, &cur, self.settings.quota_retry_minutes);
        let db = self.db.lock().unwrap();
        match u.retry_at {
            // Alasan yang sama tidak dicatat berulang-ulang.
            Some(t) if !u.attempt && cur.last_error == u.error && cur.status == u.status.code() => db.touch_publication(&p.id, t)?,
            _ => {
                db.update_publication(&p.id, &u)?;
            }
        }
        Ok(())
    }

    fn published(&self, p: &PublicationRow, url: Option<String>, id: Option<String>, msg: impl Into<String>) -> R<()> {
        self.save(&p.id, PubUpdate { post_url: url, platform_post_id: id, ..upd(S::Published, msg) })
    }

    /// Platform masih memproses: tunggu tanpa memenuhi catatan.
    fn wait(&self, p: &PublicationRow) -> R<()> {
        let age = p.submitted_at.map(|t| Utc::now() - t).unwrap_or_default();
        if age > Duration::hours(24) {
            return Err(Fail::Unsure("Sudah sehari diproses platform dan belum selesai. Periksa di aplikasinya.".into()));
        }
        let t = soon(if age > Duration::minutes(10) { 300 } else { 20 });
        if p.status == S::Submitted.code() {
            self.db.lock().unwrap().touch_publication(&p.id, t.unwrap()).map_err(|e| Fail::Busy(e.to_string()))
        } else {
            self.save(&p.id, PubUpdate { retry_at: t, ..upd(S::Submitted, "Terkirim, sedang diproses platform") })
        }
    }

    // ---------- YouTube ----------

    async fn youtube(&self, p: &PublicationRow, it: &Item, a: &AccountRow) -> R<()> {
        if let Some(id) = p.platform_post_id.as_deref().filter(|x| !x.is_empty()) {
            return self.youtube_check(p, it, id).await;
        }
        let file = it.files.first().filter(|f| is_video(f)).ok_or_else(|| Fail::Reject("YouTube hanya menerima video".into()))?;
        let size = file_size(file)?;
        let mut session = p.request_id.clone().filter(|u| u.starts_with("http"));
        let mut offset = 0;
        if let Some(u) = &session {
            match self.youtube_progress(&p.account, u, size).await? {
                Progress::Done(v) => return self.youtube_sent(p, it, &v),
                Progress::At(n) => offset = n,
                Progress::Gone => {
                    // Sesinya sudah hilang. Pastikan videonya memang belum masuk sebelum mulai lagi.
                    if let Some(v) = self.youtube_find(a, &it.title).await? {
                        return self.youtube_sent(p, it, &v);
                    }
                    session = None;
                }
            }
        }
        let mb = size as f64 / 1e6;
        let url = match session {
            Some(u) => {
                self.save(&p.id, upd(S::Submitting, format!("Melanjutkan unggahan dari {:.0}%", offset as f64 / size.max(1) as f64 * 100.0)))?;
                u
            }
            None => {
                let u = self.youtube_session(&p.account, it, file, size).await?;
                self.save(&p.id, PubUpdate { request_id: Some(u.clone()), ..upd(S::Submitting, format!("Mengunggah {mb:.0} MB ({})", privacy(&it.privacy))) })?;
                u
            }
        };
        let t = self.hub.token(&p.account).await?;
        let mut r = self.hub.http.put(&url).bearer_auth(t).timeout(Span::from_secs(3600)).header(header::CONTENT_LENGTH, size - offset).header(header::CONTENT_TYPE, mime(file));
        if offset > 0 {
            r = r.header(header::CONTENT_RANGE, format!("bytes {offset}-{}/{size}", size - 1));
        }
        let (body, sending) = self.hub.stream(&p.id, file, offset).await?;
        let r = r.body(body).send().await?;
        drop(sending);
        match r.status().as_u16() {
            200..300 => self.youtube_sent(p, it, &json_of(r).await?),
            308 => Err(Fail::Net("unggahan belum lengkap".into())),
            // 5xx dan sesi hilang diperiksa lagi lewat statusnya, bukan dikirim ulang.
            404 | 410 | 500.. => Err(Fail::Net("YouTube belum menjawab".into())),
            s => Err(google_fail(s, &json_of(r).await?)),
        }
    }

    async fn youtube_session(&self, account: &str, it: &Item, file: &Path, size: u64) -> R<String> {
        let clean = |s: &str| s.replace(['<', '>'], "");
        let desc = if it.own { it.text.clone() } else { format!("{}\n\n{}", it.text, it.tags.join(" ")) };
        let mut tags: Vec<String> = vec![];
        let mut len = 0;
        for t in it.tags.iter().map(|t| clean(t.trim_start_matches('#'))).filter(|t| !t.is_empty()) {
            len += t.chars().count() + 3;
            if len > 450 {
                break;
            }
            tags.push(t);
        }
        let meta = json!({
            "snippet":{"title":cut(clean(&it.title).trim(), 100, 400),"description":cut(clean(&desc).trim(), 5000, 5000),"tags":tags,"categoryId":self.settings.youtube_category_id},
            "status":{"privacyStatus":it.privacy,"selfDeclaredMadeForKids":it.kids}
        });
        let t = self.hub.token(account).await?;
        let r = self.hub.http.post(format!("{}/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status", self.hub.hosts.youtube))
            .bearer_auth(t).header("X-Upload-Content-Length", size).header("X-Upload-Content-Type", mime(file)).json(&meta).timeout(Span::from_secs(60)).send().await?;
        let loc = r.headers().get(header::LOCATION).and_then(|h| h.to_str().ok()).map(String::from);
        google(r).await?;
        let loc = loc.ok_or_else(|| Fail::Busy("YouTube tidak memberi alamat unggah".into()))?;
        // Token hanya boleh dikirim ke Google.
        let (u, base) = (Url::parse(&loc).map_err(reject)?, Url::parse(&self.hub.hosts.youtube).map_err(reject)?);
        if u.origin() != base.origin() && !(u.scheme() == "https" && u.host_str().is_some_and(|h| h.ends_with(".googleapis.com"))) {
            return Err(Fail::Reject("Alamat unggah YouTube tidak dikenali".into()));
        }
        Ok(loc)
    }

    async fn youtube_progress(&self, account: &str, url: &str, size: u64) -> R<Progress> {
        let t = self.hub.token(account).await?;
        let r = self.hub.http.put(url).bearer_auth(t).header(header::CONTENT_RANGE, format!("bytes */{size}")).header(header::CONTENT_LENGTH, 0).timeout(Span::from_secs(60)).send().await?;
        Ok(match r.status().as_u16() {
            200..300 => Progress::Done(json_of(r).await?),
            308 => Progress::At(r.headers().get(header::RANGE).and_then(|h| h.to_str().ok()).and_then(|h| h.rsplit('-').next()?.parse::<u64>().ok()).map(|n| (n + 1).min(size)).unwrap_or(0)),
            404 | 410 => Progress::Gone,
            s => return Err(google_fail(s, &json_of(r).await?)),
        })
    }

    /// Cari video berjudul sama yang baru masuk kanal dan belum tercatat di sini.
    async fn youtube_find(&self, a: &AccountRow, title: &str) -> R<Option<Value>> {
        let c = self.hub.youtube(&a.id, "channels?part=contentDetails&mine=true").await?;
        let list = text(&c["items"][0]["contentDetails"]["relatedPlaylists"]["uploads"]);
        if list.is_empty() {
            return Ok(None);
        }
        let v = self.hub.youtube(&a.id, &format!("playlistItems?part=snippet&maxResults=50&playlistId={}", enc(&list))).await?;
        let want = cut(title.replace(['<', '>'], "").trim(), 100, 400);
        for i in v["items"].as_array().into_iter().flatten() {
            let s = &i["snippet"];
            let fresh = text(&s["publishedAt"]).parse::<DateTime<Utc>>().is_ok_and(|t| Utc::now() - t < Duration::days(8));
            let id = text(&s["resourceId"]["videoId"]);
            if fresh && text(&s["title"]).trim() == want && !self.db.lock().unwrap().post_known(&id).unwrap_or(true) {
                return Ok(Some(json!({"id":id})));
            }
        }
        Ok(None)
    }

    fn youtube_sent(&self, p: &PublicationRow, it: &Item, v: &Value) -> R<()> {
        let id = v["id"].as_str().filter(|x| !x.is_empty()).ok_or_else(|| Fail::Unsure("YouTube menerima videonya tetapi tidak mengirim ID. Periksa di YouTube Studio.".into()))?;
        self.save(&p.id, PubUpdate {
            platform_post_id: Some(id.into()), post_url: Some(youtube_url(id, it.long)), retry_at: soon(15), mark_submitted: true, attempt: true,
            ..upd(S::Submitted, "Unggahan selesai, YouTube sedang memprosesnya")
        })
    }

    async fn youtube_check(&self, p: &PublicationRow, it: &Item, id: &str) -> R<()> {
        // Thumbnail Shorts hanya diterima setelah videonya selesai diproses.
        let short = !it.long && it.thumb.is_some();
        let v = self.hub.youtube(&p.account, &format!("videos?part=status{}&id={}", if short { ",processingDetails" } else { "" }, enc(id))).await?;
        let s = &v["items"][0]["status"];
        let busy = short && v["items"][0]["processingDetails"]["processingStatus"] == "processing" && p.submitted_at.is_none_or(|t| Utc::now() - t < Duration::hours(1));
        match s["uploadStatus"].as_str().unwrap_or("") {
            "processed" if busy => self.wait(p),
            "processed" => {
                let now = text(&s["privacyStatus"]);
                let extra = self.youtube_thumbnail(p, it, id).await;
                let msg = if now == it.privacy || now.is_empty() { format!("Terbit ({})", privacy(&it.privacy)) } else { format!("Sudah masuk YouTube, tetapi YouTube menjadikannya {}", privacy(&now)) };
                self.published(p, Some(youtube_url(id, it.long)), Some(id.into()), msg + &extra)
            }
            "failed" => Err(Fail::Reject(format!("YouTube gagal memproses video: {}", text(&s["failureReason"])))),
            "rejected" => Err(Fail::Reject(format!("YouTube menolak video: {}", match s["rejectionReason"].as_str().unwrap_or("") {
                "duplicate" => "video yang sama sudah pernah diunggah".into(),
                "copyright" | "claim" => "klaim hak cipta".into(),
                "length" => "terlalu panjang untuk channel ini".into(),
                x => x.to_string(),
            }))),
            "deleted" => Err(Fail::Unsure("Videonya sudah dihapus di YouTube".into())),
            "" if p.submitted_at.is_some_and(|t| Utc::now() - t > Duration::hours(1)) => Err(Fail::Unsure("Videonya tidak ditemukan di YouTube. Periksa di YouTube Studio.".into())),
            _ => self.wait(p),
        }
    }

    /// Pasang thumbnail; kegagalannya tidak membatalkan video yang sudah terbit.
    async fn youtube_thumbnail(&self, p: &PublicationRow, it: &Item, id: &str) -> String {
        let Some(f) = &it.thumb else { return String::new() };
        match self.put_thumbnail(&p.account, id, f).await {
            Ok(()) => ". Thumbnail terpasang".into(),
            Err(e) => {
                tracing::warn!("thumbnail {id}: {e}");
                format!(". Thumbnail belum terpasang: {e}")
            }
        }
    }

    async fn put_thumbnail(&self, account: &str, id: &str, file: &Path) -> R<()> {
        let bytes = tokio::fs::read(file).await.map_err(|_| Fail::Reject("gambarnya sudah tidak ada. Buat atau pilih lagi".into()))?;
        let t = self.hub.token(account).await?;
        let r = self.hub.http.post(format!("{}/upload/youtube/v3/thumbnails/set?uploadType=media&videoId={}", self.hub.hosts.youtube, enc(id)))
            .bearer_auth(t).header(header::CONTENT_TYPE, mime(file)).body(bytes).timeout(Span::from_secs(120)).send().await?;
        let st = r.status().as_u16();
        if (200..300).contains(&st) {
            return Ok(());
        }
        let v = json_of(r).await?;
        Err(match v["error"]["errors"][0]["reason"].as_str().unwrap_or("") {
            "forbidden" => Fail::Reject("YouTube tidak mengizinkannya untuk channel ini. Verifikasi nomor HP channel di youtube.com/verify, lalu pasang lagi".into()),
            "uploadRateLimitExceeded" => Fail::Quota("jatah thumbnail harian channel ini habis. Pasang lagi besok".into()),
            _ => google_fail(st, &v),
        })
    }

    /// Pasang thumbnail yang dipilih ke video YouTube yang sudah terbit. Mengembalikan jumlah video yang diganti.
    pub async fn send_thumbnail(&self, clip: i64) -> Result<usize> {
        let (it, l) = {
            let db = self.db.lock().unwrap();
            (item(&db.clip(clip)?.context("klip tidak ditemukan")?, self.settings), db.publications_for_clip(clip)?)
        };
        let f = it.thumb.context("pilih thumbnail-nya dulu")?;
        let mut n = 0;
        for p in l.iter().filter(|p| p.platform == "youtube" && p.status == S::Published.code() && is_own(&p.account)) {
            let Some(id) = p.platform_post_id.as_deref().filter(|x| !x.is_empty()) else { continue };
            self.put_thumbnail(&p.account, id, &f).await.map_err(|e| anyhow::anyhow!("Thumbnail belum terpasang: {e}"))?;
            self.db.lock().unwrap().publication_event(&p.id, S::Published, "Thumbnail terpasang")?;
            n += 1;
        }
        anyhow::ensure!(n > 0, "klip ini belum terbit di YouTube. Thumbnail-nya ikut terpasang saat diposting");
        Ok(n)
    }

    /// Berkas yang diterima Facebook dan Instagram.
    async fn tidy(&self, p: &PublicationRow, file: &Path) -> R<PathBuf> {
        let _one = self.hub.tidying.lock().await;
        crate::upload::tidy(self.settings, &p.platform, file, p.clip_id).await.map_err(|e| Fail::Reject(format!("Videonya tidak bisa dirapikan: {e:#}")))
    }

    // ---------- Facebook ----------

    async fn facebook(&self, p: &PublicationRow, it: &Item, post: bool) -> R<()> {
        let page = &p.account[3..];
        let Some(file) = it.files.first().filter(|f| is_video(f)) else {
            return self.facebook_once(p, it, page).await;
        };
        if let Ok(m) = crate::render::probe(self.settings, file).await
            && let Some(why) = crate::upload::problem("facebook", &m)
        {
            return Err(Fail::Reject(format!("{why}. Pendekkan klipnya di editor.")));
        }
        let file = if p.submitted_at.is_none() { self.tidy(p, file).await? } else { file.clone() };
        let size = file_size(&file)?;
        let id = match p.request_id.clone().filter(|x| !x.is_empty()) {
            Some(x) => x,
            None => {
                let v = self.hub.graph_post(&p.account, &format!("{page}/video_reels"), &[("upload_phase", "start")]).await?;
                let x = v["video_id"].as_str().map(String::from).or_else(|| count(&v["video_id"]).map(|n| n.to_string())).ok_or_else(|| Fail::Busy("Facebook tidak memberi ID video".into()))?;
                self.save(&p.id, PubUpdate { request_id: Some(x.clone()), ..upd(S::Submitting, format!("Mengunggah {:.0} MB", size as f64 / 1e6)) })?;
                x
            }
        };
        let st = self.hub.graph(&p.account, &format!("{id}?fields=status")).await?["status"].clone();
        let phase = |k: &str| st[k]["status"].as_str().unwrap_or("not_started").to_string();
        for k in ["uploading_phase", "processing_phase", "publishing_phase"] {
            if phase(k) == "error" {
                return Err(Fail::Reject(format!("Facebook menolak video: {}", st[k]["errors"][0]["message"].as_str().or(st[k]["error"]["message"].as_str()).unwrap_or("tanpa keterangan"))));
            }
        }
        let link = format!("https://www.facebook.com/reel/{id}");
        match phase("publishing_phase").as_str() {
            "complete" => return self.published(p, Some(link), Some(id), "Terbit"),
            "not_started" if p.submitted_at.is_none() => {}
            _ => return self.wait(p),
        }
        if phase("uploading_phase") != "complete" {
            let at = count(&st["uploading_phase"]["bytes_transfered"]).or_else(|| count(&st["uploading_phase"]["bytes_transferred"])).unwrap_or(0) as u64;
            if at < size {
                self.hub.rupload(&p.id, &p.account, &format!("video-upload/{GRAPH}/{id}"), &file, at).await?;
            }
        }
        let text = it.caption(post);
        self.hub.graph_post(&p.account, &format!("{page}/video_reels"), &[("upload_phase", "finish"), ("video_id", &id), ("video_state", "PUBLISHED"), ("title", &cut(&it.title, 255, 1000)), ("description", &text)]).await?;
        self.save(&p.id, PubUpdate { platform_post_id: Some(id), post_url: Some(link), retry_at: soon(20), mark_submitted: true, attempt: true, ..upd(S::Submitted, "Unggahan selesai, Facebook sedang memprosesnya") })
    }

    /// Teks dan foto: tidak bisa dicocokkan setelah putus, jadi tidak pernah dikirim dua kali.
    async fn facebook_once(&self, p: &PublicationRow, it: &Item, page: &str) -> R<()> {
        if p.request_id.as_deref() == Some(ONCE) {
            return Err(Fail::Unsure("Sambungan putus saat mengirim. Periksa dulu di Facebook, lalu tekan Coba lagi bila memang belum terbit.".into()));
        }
        let mut photos = vec![];
        for f in &it.files {
            file_size(f)?;
            let bytes = tokio::fs::read(f).await.map_err(reject)?;
            let t = self.hub.token(&p.account).await?;
            let part = reqwest::multipart::Part::bytes(bytes).file_name("foto").mime_str(mime(f)).map_err(reject)?;
            let form = reqwest::multipart::Form::new().text("published", "false").text("access_token", t).part("source", part);
            let v = meta(self.hub.http.post(format!("{}/{GRAPH}/{page}/photos", self.hub.hosts.graph)).multipart(form).timeout(Span::from_secs(300)).send().await?).await?;
            photos.push(json!({"media_fbid":text(&v["id"])}).to_string());
        }
        self.save(&p.id, PubUpdate { request_id: Some(ONCE.into()), ..upd(S::Submitting, "Mengirim post") })?;
        let keys: Vec<String> = (0..photos.len()).map(|i| format!("attached_media[{i}]")).collect();
        let mut form: Vec<(&str, &str)> = vec![("message", &it.text)];
        form.extend(keys.iter().map(|k| k.as_str()).zip(photos.iter().map(|x| x.as_str())));
        let v = match self.hub.graph_post(&p.account, &format!("{page}/feed"), &form).await {
            Ok(v) => v,
            Err(e @ (Fail::Net(_) | Fail::Busy(_))) => return Err(e),
            Err(e) => {
                // Ditolak dengan jelas, jadi aman dicoba lagi nanti.
                self.save(&p.id, PubUpdate { request_id: Some(String::new()), ..upd(S::Submitting, "Ditolak Facebook") })?;
                return Err(e);
            }
        };
        let id = text(&v["id"]);
        self.published(p, Some(format!("https://www.facebook.com/{id}")), Some(id), "Terbit")
    }

    // ---------- Instagram ----------

    async fn instagram(&self, p: &PublicationRow, it: &Item, post: bool) -> R<()> {
        let ig = &p.account[3..];
        let file = it.files.first().filter(|f| is_video(f)).ok_or_else(|| Fail::Reject("Instagram hanya menerima video dari komputer. Foto harus sudah ada di alamat web publik.".into()))?;
        let caption = cut(&it.caption(post), 2200, 8800);
        if let Some(id) = p.request_id.as_deref().and_then(|x| x.strip_prefix("siap:")) {
            let v = self.hub.graph(&p.account, &format!("{id}?fields=status_code,status")).await?;
            return match v["status_code"].as_str().unwrap_or("") {
                "FINISHED" => {
                    let r = self.hub.graph_post(&p.account, &format!("{ig}/media_publish"), &[("creation_id", id)]).await?;
                    self.instagram_done(p, &text(&r["id"])).await
                }
                "PUBLISHED" => {
                    // Jawaban saat terbit tidak sampai: cari post terbaru dengan teks yang sama.
                    let l = self.hub.graph(&p.account, &format!("{ig}/media?fields=id,caption&limit=10")).await?;
                    let m = l["data"].as_array().into_iter().flatten().find(|m| text(&m["caption"]).trim() == caption.trim()).map(|m| text(&m["id"])).unwrap_or_default();
                    self.instagram_done(p, &m).await
                }
                "ERROR" => Err(Fail::Reject(format!("Instagram gagal memproses video: {}", text(&v["status"])))),
                "EXPIRED" => {
                    self.save(&p.id, PubUpdate { request_id: Some(String::new()), retry_at: soon(5), ..upd(S::RetryScheduled, "Unggahan kedaluwarsa sebelum terbit, diulang") })
                }
                _ => self.wait(p),
            };
        }
        let file = self.tidy(p, file).await?;
        // Wadah yang belum selesai diunggah belum pernah terbit, jadi aman dibuat baru.
        let v = self.hub.graph_post(&p.account, &format!("{ig}/media"), &[("media_type", "REELS"), ("upload_type", "resumable"), ("caption", &caption), ("share_to_feed", "true")]).await?;
        let id = v["id"].as_str().ok_or_else(|| Fail::Busy("Instagram tidak memberi ID unggahan".into()))?.to_string();
        self.save(&p.id, upd(S::Submitting, format!("Mengunggah {:.0} MB", file_size(&file)? as f64 / 1e6)))?;
        self.hub.rupload(&p.id, &p.account, &format!("ig-api-upload/{GRAPH}/{id}"), &file, 0).await?;
        self.save(&p.id, PubUpdate { request_id: Some(format!("siap:{id}")), retry_at: soon(20), mark_submitted: true, attempt: true, ..upd(S::Submitted, "Unggahan selesai, Instagram sedang memprosesnya") })
    }

    async fn instagram_done(&self, p: &PublicationRow, id: &str) -> R<()> {
        // Sudah terbit; tautannya pelengkap saja.
        let url = if id.is_empty() { None } else { self.hub.graph(&p.account, &format!("{id}?fields=permalink")).await.ok().and_then(|v| v["permalink"].as_str().map(String::from)) };
        self.published(p, url, Some(id.to_string()).filter(|x| !x.is_empty()), "Terbit")
    }
}

enum Progress {
    Done(Value),
    At(u64),
    Gone,
}

fn youtube_url(id: &str, long: bool) -> String {
    if long { format!("https://www.youtube.com/watch?v={id}") } else { format!("https://www.youtube.com/shorts/{id}") }
}

fn privacy(p: &str) -> &'static str {
    match p {
        "public" => "publik",
        "unlisted" => "tidak publik",
        _ => "pribadi",
    }
}

pub fn classify(e: &Fail, p: &PublicationRow, quota_minutes: i64) -> PubUpdate {
    let status = S::parse(&p.status).unwrap_or(S::Queued);
    let err = Some(e.to_string());
    let later = |s: S, m: i64| PubUpdate { retry_at: Some(Utc::now() + Duration::minutes(m)), error: err.clone(), ..upd(s, e.to_string()) };
    match e {
        Fail::Net(_) => later(status, 1),
        Fail::Quota(_) => later(S::WaitingQuota, quota_minutes),
        Fail::Auth(_) => later(status, 15),
        Fail::Unsure(_) => later(S::NeedsCheck, 60 * 24),
        Fail::Busy(_) if p.attempts < MAX_ATTEMPTS => PubUpdate { attempt: true, ..later(S::RetryScheduled, 5 * (1 << p.attempts.clamp(0, 5))) },
        // Sesuatu sudah terkirim: jangan dianggap gagal total.
        Fail::Busy(_) if p.submitted_at.is_some() || p.request_id.as_deref() == Some(ONCE) => later(S::NeedsCheck, 60 * 24),
        Fail::Busy(_) | Fail::Reject(_) => PubUpdate { error: err.clone(), attempt: true, ..upd(S::Failed, e.to_string()) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc7636() {
        assert_eq!(b64url(&Sha256::digest(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn reads_only_desktop_clients() {
        let ok = r#"{"installed":{"client_id":"1-a.apps.googleusercontent.com","client_secret":"x"}}"#;
        assert_eq!(google_client(ok).unwrap().id, "1-a.apps.googleusercontent.com");
        assert!(google_client(&ok.replace("installed", "web")).err().unwrap().to_string().contains("desktop"));
        assert!(google_client("{}").is_err());
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("lain.json"), "{}").unwrap();
        assert!(find_google_file(t.path(), &[]).is_none());
        let f = t.path().join("client_secret_1.json");
        std::fs::write(&f, ok.replace("{\"client_id", "{\"project_id\":\"personal-mode-app-1\",\"client_id")).unwrap();
        assert_eq!(find_google_file(t.path(), &[]), Some(f.clone()));
        assert!(find_google_file(t.path(), &["1-a.apps.googleusercontent.com".into()]).is_none());
        assert_eq!(google_client(&std::fs::read_to_string(f).unwrap()).unwrap().project, "personal-mode-app-1");
    }

    #[test]
    fn sorts_failures() {
        let g = |s, r: &str| google_fail(s, &json!({"error":{"errors":[{"reason":r}],"message":"x"}}));
        assert!(matches!(g(403, "quotaExceeded"), Fail::Quota(_)));
        assert!(matches!(g(400, "uploadLimitExceeded"), Fail::Quota(_)));
        assert!(matches!(google_fail(400, &json!({"error":"invalid_grant"})), Fail::Auth(_)));
        assert!(matches!(g(503, "x"), Fail::Busy(_)));
        assert!(matches!(g(400, "invalidTitle"), Fail::Reject(_)));
        let m = |c: i64| meta_fail(400, &json!({"error":{"code":c,"message":"x"}}));
        assert!(matches!(m(190), Fail::Auth(_)));
        assert!(matches!(m(613), Fail::Quota(_)));
        assert!(matches!(m(100), Fail::Reject(_)));
    }

    #[tokio::test]
    async fn login_page_needs_the_right_state() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let t = tokio::spawn(async move { wait_code(l, "abc").await });
        assert_eq!(reqwest::get(format!("{base}/?code=jahat&state=salah")).await.unwrap().status(), 404);
        assert_eq!(reqwest::get(format!("{base}/favicon.ico")).await.unwrap().status(), 404);
        assert_eq!(reqwest::get(format!("{base}/?state=abc&code=4%2Fxy")).await.unwrap().status(), 200);
        assert_eq!(t.await.unwrap().unwrap(), "4/xy");
    }
}
