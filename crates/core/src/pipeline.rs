//! Satu putaran: pindai → pilih → susun timeline → render → periksa → antrekan (bila diaktifkan).
//! Tiap putaran menghasilkan paling banyak satu klip. Semua langkah tersimpan sehingga bisa dilanjutkan.

use crate::config::{ChannelConfig, ChannelRule, Settings, MediaPolicy};
use crate::db::UsageRecord;
use crate::discovery::{Discovery, URL_CHANNEL};
use crate::media::{self, MediaAccess, MediaSource, Transcript};
use crate::model::*;
use crate::publish::{self, SharedDb};
use crate::selection::{Candidate, SelectionContext, verification_targets};
use crate::timeline::{self, Limits, Plan, PlanRequest, Role, Segment};
use crate::{copywriting, render, seo, voice};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Duration, Utc};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::{Semaphore, SemaphorePermit};

/// Sumber yang gagal dicoba tidak diulang selama ini.
const REJECT_COOLDOWN_H: i64 = 6;
/// Batas verifikasi entri terbaru per kanal per putaran.
const MAX_NEWEST_CHECKS: usize = 6;

pub struct Ctx {
    pub db: SharedDb,
    pub settings: Settings,
    pub discovery: Discovery,
    pub shared: Arc<Shared>,
}

/// Yang dipakai bersama oleh putaran yang berjalan bersamaan.
pub struct Shared {
    /// Live yang sedang dikerjakan tiap putaran, supaya dua automation tidak mengambil live yang sama.
    taken: Mutex<Vec<(i64, UsageRecord)>>,
    /// Render digilir satu per satu supaya laptop RAM 8 GB tetap kuat.
    heavy: Semaphore,
}

impl Default for Shared {
    fn default() -> Self {
        Self { taken: Mutex::default(), heavy: Semaphore::new(1) }
    }
}

/// Melepas live milik putaran ini saat selesai, gagal, atau dihentikan.
pub(crate) struct Release<'a>(pub(crate) &'a Shared, pub(crate) i64);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.taken.lock().unwrap().retain(|x| x.0 != self.1);
    }
}

impl Ctx {
    /// Tandai live ini milik putaran `run`. `Some(alasan)` bila sudah dipakai atau sedang dikerjakan putaran lain.
    pub(crate) fn claim(&self, run: i64, e: &SourceEntry) -> Result<Option<String>> {
        let mut taken = self.shared.taken.lock().unwrap();
        let window = self.settings.duplicate_title_window_hours;
        let others: Vec<UsageRecord> = taken.iter().filter(|x| x.0 != run).map(|x| x.1.clone()).collect();
        if crate::selection::duplicate_reason(e, &others, window).is_some() {
            return Ok(Some("sedang dikerjakan automation lain".into()));
        }
        if let Some(r) = crate::selection::duplicate_reason(e, &self.db.lock().unwrap().usage_records()?, window) {
            return Ok(Some(r));
        }
        taken.retain(|x| x.0 != run);
        taken.push((run, UsageRecord { source_id: e.id.clone(), channel_id: e.channel_id.clone(), title_norm: crate::db::normalize_title(&e.title), ended_at: e.ended_at }));
        Ok(None)
    }

    /// Giliran untuk pekerjaan yang berat di memori. Dilepas saat hasilnya di-drop.
    pub(crate) async fn heavy(&self, cycle: &str, step: &str) -> SemaphorePermit<'_> {
        if let Ok(p) = self.shared.heavy.try_acquire() {
            return p;
        }
        self.say(cycle, step, "info", "Menunggu giliran: automation lain sedang merender");
        self.shared.heavy.acquire().await.expect("semaphore tidak pernah ditutup")
    }

    /// Catatan automation; kegagalan mencatat tidak boleh menghentikan pekerjaan.
    pub(crate) fn say(&self, cycle: &str, step: &str, level: &str, m: impl AsRef<str>) {
        let r = self.db.lock().unwrap().flow(cycle, step, level, m.as_ref());
        if let Err(e) = r {
            tracing::warn!("automation: {e:#}");
        }
    }
}

/// Lama proses yang enak dibaca.
pub(crate) fn took(t: std::time::Instant) -> String {
    let s = t.elapsed().as_secs_f64();
    if s < 60.0 { format!("{s:.1} detik").replace('.', ",") } else { format!("{} menit {} detik", s as u64 / 60, s as u64 % 60) }
}

pub(crate) fn clock(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Clip(i64),
    Exhausted,
    /// AI yang tersambung sedang tidak bisa dipakai; dicoba lagi nanti.
    Waiting(String),
}

/// Klip dari alamat video yang ditempel pengguna.
pub const URL_KIND: &str = "url";

pub struct ManualRequest {
    pub path: PathBuf,
    pub at: f64,
    pub transcript: Option<PathBuf>,
    pub hook: String,
    pub title: String,
}

macro_rules! db {
    ($c:expr) => {
        $c.db.lock().unwrap()
    };
}

fn now(d: &Discovery) -> DateTime<Utc> {
    match d {
        Discovery::Fixture(f) => f.now.unwrap_or_else(Utc::now),
        _ => Utc::now(),
    }
}

pub fn clip_dir(s: &Settings, clip: i64) -> PathBuf {
    s.work_dir.join(format!("klip{clip}"))
}

/// Jalankan satu putaran otomatis dan catat hasilnya. Kesalahan ikut tersimpan sebagai status putaran.
pub async fn run_auto(ctx: &Ctx, kind: &str) -> Result<Outcome> {
    let run = {
        let db = db!(ctx);
        let run = db.create_run(kind)?;
        db.conn.execute("UPDATE runs SET automation=?2 WHERE id=?1", rusqlite::params![run, ctx.settings.automation])?;
        run
    };
    let name = ctx.settings.automations.iter().find(|a| a.id == ctx.settings.automation).map(|a| format!(" untuk {}", a.name)).unwrap_or_default();
    let (c, t) = (format!("r{run}"), std::time::Instant::now());
    ctx.say(&c, "mulai", "ok", format!("Putaran {run}{name} dimulai {}", if kind == "auto" { "oleh jadwal otomatis" } else { "karena tombol Jalankan sekarang" }));
    let r = auto(ctx, run).await;
    match &r {
        Ok(Outcome::Clip(k)) => ctx.say(&c, "selesai", "ok", format!("Putaran selesai dalam {}. Klip {k} siap.", took(t))),
        Ok(Outcome::Waiting(w)) => ctx.say(&c, "tunggu", "info", format!("Menunggu AI. {w}")),
        Ok(Outcome::Exhausted) => ctx.say(&c, "selesai", "ok", format!("Putaran selesai dalam {} tanpa klip", took(t))),
        Err(e) => ctx.say(&c, "selesai", "salah", format!("Putaran berhenti setelah {}: {e:#}", took(t))),
    }
    match r {
        Ok(o) => Ok(o),
        Err(e) => {
            db!(ctx).set_run_status(run, RunStatus::Failed, &format!("{e:#}"))?;
            Err(e)
        }
    }
}

pub(crate) async fn scan(ctx: &Ctx, run: i64) -> Result<()> {
    let s = &ctx.settings;
    let chans: Vec<&ChannelConfig> = s.channels.iter().filter(|c| c.enabled).collect();
    if chans.is_empty() {
        bail!("belum ada channel yang aktif");
    }
    let mut failed = vec![];
    let cy = format!("r{run}");
    ctx.say(&cy, "pindai", "mulai", format!("Memeriksa {} channel dan topik, sampai {} live tiap sumber", chans.len(), s.entries_per_channel));
    for ch in &chans {
        let t = std::time::Instant::now();
        db!(ctx).run_event(run, RunStatus::Scanning, &format!("Memindai {}", ch.name))?;
        match ctx.discovery.list_lives(ch, s.entries_per_channel).await {
            Ok(mut list) => {
                let db = db!(ctx);
                // Live yang sudah tercatat milik channel lain tetap di channel itu.
                if ch.is_topic() {
                    list.retain(|e| db.source(&e.id).ok().flatten().is_none_or(|x| x.channel_id == ch.id));
                }
                for e in &list {
                    db.upsert_source(e)?;
                }
                db.mark_channel_scan(&ch.id, None)?;
                db.flow(&cy, "pindai", "info", &format!("{}: {} live ditemukan ({})", ch.name, list.len(), took(t)))?;
            }
            Err(e) => {
                let m = format!("{e:#}");
                let db = db!(ctx);
                db.mark_channel_scan(&ch.id, Some(&m))?;
                db.run_event(run, RunStatus::Scanning, &format!("{} gagal dipindai: {m}", ch.name))?;
                db.flow(&cy, "pindai", "salah", &format!("{} gagal diperiksa: {m}", ch.name))?;
                failed.push(m);
                continue;
            }
        }
        verify_channel(ctx, run, ch).await?;
    }
    if failed.len() == chans.len() {
        bail!("semua channel gagal dipindai: {}", failed[0]);
    }
    ctx.say(&cy, "pindai", "ok", format!("{} dari {} channel berhasil diperiksa", chans.len() - failed.len(), chans.len()));
    Ok(())
}

async fn verify(ctx: &Ctx, run: i64, e: &SourceEntry) -> Result<Option<SourceEntry>> {
    match ctx.discovery.verify(e).await {
        Ok(v) => {
            let db = db!(ctx);
            db.upsert_source(&v)?;
            let ended = v.ended_at.map(|t| t.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string());
            db.flow(&format!("r{run}"), "pindai", "info", &format!("Detail dibaca: {} (selesai {}, subtitle {})", v.title,
                ended.as_deref().unwrap_or("belum diketahui"), if v.has_transcript == Some(true) { "ada" } else { "belum ada" }))?;
            Ok(Some(v))
        }
        Err(err) => {
            db!(ctx).run_event(run, RunStatus::Scanning, &format!("Verifikasi {} gagal: {err:#}", e.id))?;
            Ok(None)
        }
    }
}

/// Periksa dua entri terbaru dan dua terpopuler, lalu teruskan ke entri terbaru berikutnya selama masih dalam jendela 72 jam.
async fn verify_channel(ctx: &Ctx, run: i64, ch: &ChannelConfig) -> Result<()> {
    let (entries, usage) = {
        let db = db!(ctx);
        (db.sources_for_channel(&ch.id)?, db.usage_records()?)
    };
    let fresh = |e: &SourceEntry| e.verified && e.ended_at.is_some() && e.has_transcript == Some(true);
    let mut done: HashMap<String, SourceEntry> = entries.iter().filter(|e| fresh(e)).map(|e| (e.id.clone(), e.clone())).collect();
    for id in verification_targets(&entries, &usage) {
        if done.contains_key(&id) {
            continue;
        }
        if let Some(e) = entries.iter().find(|e| e.id == id)
            && let Some(v) = verify(ctx, run, e).await?
        {
            done.insert(id, v);
        }
    }
    let used: HashSet<&str> = usage.iter().map(|u| u.source_id.as_str()).collect();
    let cutoff = now(&ctx.discovery) - Duration::hours(ctx.settings.recent_window_hours);
    for e in entries.iter().filter(|e| !used.contains(e.id.as_str())).take(MAX_NEWEST_CHECKS) {
        let v = match done.get(&e.id) {
            Some(v) => Some(v.clone()),
            None => verify(ctx, run, e).await?,
        };
        if v.and_then(|v| v.ended_at).map(|t| t < cutoff).unwrap_or(false) {
            break;
        }
    }
    Ok(())
}

/// Urutan kandidat dari data yang tersimpan: (terbaru, arsip, dilewati).
#[allow(clippy::type_complexity)]
pub fn candidates(ctx: &Ctx) -> Result<(Vec<Candidate>, Vec<Candidate>, Vec<crate::selection::Skipped>)> {
    let db = db!(ctx);
    let usage = db.usage_records()?;
    let turns: HashMap<String, Option<DateTime<Utc>>> = db.channel_turns()?.into_iter().collect();
    let access = MediaAccess::new(&ctx.settings);
    let mut entries = HashMap::new();
    for ch in &ctx.settings.channels {
        let mut l = db.sources_for_channel(&ch.id)?;
        // Subtitle YouTube tidak wajib bila transkripnya ada di sini atau videonya bisa ditulis Whisper.
        for e in l.iter_mut().filter(|e| e.has_transcript == Some(false)) {
            let local = matches!(access.media_for(&e.id, ch), Some(MediaSource::Local(_)));
            if access.local_transcript(&e.id).is_some() || (local && crate::fx::whisper_model().exists()) {
                e.has_transcript = Some(true);
            }
        }
        entries.insert(ch.id.clone(), l);
    }
    let sel = SelectionContext {
        now: now(&ctx.discovery),
        channels: &ctx.settings.channels,
        entries: &entries,
        usage: &usage,
        turns: &turns,
        recent_window_hours: ctx.settings.recent_window_hours,
        duplicate_title_window_hours: ctx.settings.duplicate_title_window_hours,
    };
    let (recent, mut skipped) = sel.recent();
    let seen: HashSet<String> = recent.iter().map(|c| c.entry.id.clone()).chain(skipped.iter().map(|s| s.entry.id.clone())).collect();
    let (archive, s2) = sel.archive(&seen);
    skipped.extend(s2);
    Ok((recent, archive, skipped))
}

fn wait(ctx: &Ctx, run: i64, why: String) -> Result<Outcome> {
    db!(ctx).set_run_status(run, RunStatus::Waiting, &why)?;
    Ok(Outcome::Waiting(why))
}

async fn auto(ctx: &Ctx, run: i64) -> Result<Outcome> {
    let s = &ctx.settings;
    if crate::anim::active(s).await {
        if let Some(w) = crate::anim::down() {
            return wait(ctx, run, w);
        }
        match resume(ctx, run).await {
            Ok(None) => {}
            Ok(Some(c)) => return Ok(Outcome::Clip(c)),
            Err(e) => return match e.downcast::<crate::anim::Waiting>() { Ok(w) => wait(ctx, run, w.0), Err(e) => Err(e) },
        }
    }
    scan(ctx, run).await?;
    let cy = format!("r{run}");
    ctx.say(&cy, "pilih", "mulai", format!("Mengurutkan live: {} jam terakhir dulu, lalu arsip yang belum pernah dipakai", s.recent_window_hours));
    let (recent, archive, skipped) = candidates(ctx)?;
    let access = MediaAccess::new(s);
    let cooldown = db!(ctx).recently_rejected(Utc::now() - Duration::hours(REJECT_COOLDOWN_H))?;
    let mut no_media = 0;
    let mut cooling = 0;
    let mut list = vec![];
    for c in recent.into_iter().chain(archive) {
        let Some(ch) = s.channel(&c.entry.channel_id) else { continue };
        if cooldown.contains(&c.entry.id) {
            cooling += 1;
        } else if access.media_for(&c.entry.id, ch).is_none() {
            no_media += 1;
        } else {
            list.push(c);
        }
    }
    {
        let db = db!(ctx);
        db.set_run_status(run, RunStatus::Selecting, &format!("{} kandidat siap dicoba, {no_media} tanpa media yang diizinkan", list.len()))?;
        // Riwayat pemakaian lama tidak perlu dicatat ulang tiap putaran.
        for (i, k) in skipped.iter().filter(|k| !k.reason.starts_with("ID sumber")).take(20).enumerate() {
            db.add_candidate(run, &k.entry, Pool::Recent, i, "skipped", &k.reason)?;
            db.flow(&cy, "pilih", "info", &format!("Dilewati: {} ({})", k.entry.title, k.reason))?;
        }
        if cooling + no_media > 0 {
            db.flow(&cy, "pilih", "info", &format!("{cooling} live baru saja gagal dan diistirahatkan {REJECT_COOLDOWN_H} jam, {no_media} tidak punya izin atau berkas video"))?;
        }
        for (i, c) in list.iter().take(5).enumerate() {
            db.flow(&cy, "pilih", "info", &format!("Urutan {}: {} ({})", i + 1, c.entry.title, c.reason))?;
        }
        db.flow(&cy, "pilih", if list.is_empty() { "salah" } else { "ok" }, &format!("{} live siap dicoba, paling banyak {} percobaan", list.len(), s.max_attempts_per_run))?;
    }
    let mut tries = 0;
    let _release = Release(&ctx.shared, run);
    for (rank, c) in list.iter().enumerate() {
        if tries >= s.max_attempts_per_run {
            let db = db!(ctx);
            for (i, x) in list[rank..].iter().take(10).enumerate() {
                db.add_candidate(run, &x.entry, x.pool, rank + i, "not_tried", "Batas percobaan putaran ini tercapai")?;
            }
            break;
        }
        // Dicek lagi: putaran lain bisa mengambilnya setelah daftar ini dibuat.
        if let Some(why) = ctx.claim(run, &c.entry)? {
            ctx.say(&cy, "pilih", "info", format!("Dilewati: {} ({why})", c.entry.title));
            continue;
        }
        tries += 1;
        db!(ctx).set_run_attempts(run, tries)?;
        match prepare(ctx, run, c).await {
            Ok(clip) => {
                {
                    let db = db!(ctx);
                    db.add_candidate(run, &c.entry, c.pool, rank, "selected", &c.reason)?;
                    db.set_run_selection(run, &c.entry.id, &c.reason, tries)?;
                    for (i, x) in list[rank + 1..].iter().take(10).enumerate() {
                        db.add_candidate(run, &x.entry, x.pool, rank + 1 + i, "not_tried", "Klip sudah ditemukan")?;
                    }
                    db.set_run_status(run, RunStatus::Rendering, &format!("Merender klip dari: {}", c.entry.title))?;
                }
                if let Err(e) = produce(ctx, clip).await {
                    unfinished(ctx, clip, None, &e)?;
                    if let Some(w) = e.downcast_ref::<crate::anim::Waiting>() {
                        // Live ini milik klip yang menunggu; putaran lain tidak mengambilnya.
                        db!(ctx).record_usage(&c.entry, "openklip")?;
                        return wait(ctx, run, w.0.clone());
                    }
                    db!(ctx).add_candidate(run, &c.entry, c.pool, rank, "rejected", &format!("Render gagal: {e:#}"))?;
                    return Err(e.context("render klip"));
                }
                compile(ctx).await;
                return Ok(Outcome::Clip(clip));
            }
            Err(e) if e.is::<crate::anim::Waiting>() => return wait(ctx, run, format!("{e:#}")),
            Err(e) => {
                ctx.say(&cy, "momen", "info", format!("Ditolak: {e:#}. Lanjut ke live berikutnya."));
                db!(ctx).add_candidate(run, &c.entry, c.pool, rank, "rejected", &format!("{e:#}"))?
            }
        }
    }
    let why = if list.is_empty() && no_media > 0 {
        format!("{no_media} kandidat tidak punya media yang diizinkan. Taruh berkas video di pustaka media, atau nyalakan izin ambil media untuk channelnya.")
    } else {
        format!("{tries} kandidat dicoba, belum ada momen yang lolos; {cooling} sedang jeda")
    };
    ctx.say(&cy, "momen", "salah", &why);
    db!(ctx).set_run_status(run, RunStatus::Exhausted, &why)?;
    Ok(Outcome::Exhausted)
}

/// Buat video panjang bila klip otomatis yang belum tergabung sudah cukup. Kegagalannya tidak membatalkan klip yang baru jadi.
async fn compile(ctx: &Ctx) {
    let id = {
        let db = db!(ctx);
        crate::long::due(&db, ctx.settings.long_every, ctx.settings.long_minutes).and_then(|l| l.map(|l| crate::long::create(&db, &l, "", true)).transpose()).and_then(|id| {
            if let Some(id) = id {
                db.conn.execute("UPDATE clips SET automation=?2 WHERE id=?1", rusqlite::params![id, ctx.settings.automation])?;
            }
            Ok(id)
        })
    };
    match id {
        Ok(None) => {}
        Ok(Some(id)) => {
            if let Err(e) = finish(ctx, id).await {
                tracing::warn!("video panjang: {e:#}");
            }
        }
        Err(e) => tracing::warn!("video panjang: {e:#}"),
    }
}

/// Kerjakan klip yang sudah tercatat; bila gagal, alasannya tersimpan di klip dan automation.
pub async fn finish(ctx: &Ctx, clip: i64) -> Result<()> {
    let r = produce(ctx, clip).await;
    if let Err(e) = &r {
        unfinished(ctx, clip, None, e)?;
        if !e.is::<crate::anim::Waiting>() {
            db!(ctx).flow(&crate::db::cycle(None, clip), "selesai", "salah", &format!("{e:#}"))?;
        }
    }
    r
}

/// Periksa satu kandidat sampai punya rencana cerita yang lolos validasi.
async fn prepare(ctx: &Ctx, run: i64, c: &Candidate) -> Result<i64> {
    let s = &ctx.settings;
    let ch = s.channel(&c.entry.channel_id).context("channel tidak dikenal")?;
    db!(ctx).set_run_status(run, RunStatus::Planning, &format!("Memeriksa: {}", c.entry.title))?;
    let cy = format!("r{run}");
    ctx.say(&cy, "momen", "mulai", format!("Mencoba: {} ({})", c.entry.title, ch.name));
    let entry = if c.entry.verified {
        c.entry.clone()
    } else {
        let v = verify(ctx, run, &c.entry).await?.context("metadata tidak bisa diverifikasi")?;
        if !v.is_finished_live() {
            bail!("bukan live yang sudah selesai");
        }
        if let Some(r) = ctx.claim(run, &v)? {
            bail!(r);
        }
        v
    };
    let access = MediaAccess::new(s);
    let source = access.media_for(&entry.id, ch).context("media tidak tersedia")?;
    let transcript = match (access.transcript(&entry.id).await, &source) {
        (Ok(t), _) => t,
        // Video sendiri tanpa subtitle: ucapannya ditulis di komputer ini.
        (Err(_), MediaSource::Local(p)) => {
            let _turn = ctx.heavy(&cy, "momen").await;
            listen(s, p, 0.0, f64::INFINITY).await.context("video ini belum punya transkrip")?
        }
        (Err(e), _) => return Err(e),
    };
    ctx.say(&cy, "momen", "info", format!("Transkrip dibaca: {} kalimat, {} kata", transcript.cues.len(), transcript.words.len()));
    let t = std::time::Instant::now();
    ctx.say(&cy, "momen", "info", if s.ai_planner { "AI membaca transkrip dan mencari satu momen utuh: awal, kejadian, penyelesaian, reaksi" } else { "Mencari momen dengan cara bawaan, tanpa AI" });
    let media_duration = match &source {
        MediaSource::Local(p) => Some(render::probe(s, p).await?.duration),
        MediaSource::Remote { .. } => entry.duration_s,
    };
    // Diriset sebelum AI bekerja, supaya judul dan hashtag ditulis dengan kata kunci yang memang dicari orang.
    let topic = if s.seo_research_enabled && matches!(ctx.discovery, Discovery::YtDlp { .. }) { research(ctx, &seo::query_for(&entry.title, &ch.name)).await } else { None };
    let mut hint = crate::learn::hint(&db!(ctx), s, &entry.channel_id);
    crate::learn::with_topic(&mut hint, topic.as_ref());
    refresh_advice(ctx);
    if s.ai_planner && !crate::saran::block(s).is_empty() {
        let n = crate::saran::lessons(&db!(ctx)).len();
        ctx.say(&cy, "momen", "info", format!("AI membaca saran.md: {n} pelajaran dari video sendiri, riset SEO, dan catatanmu"));
    }
    if !hint.text.is_empty() {
        ctx.say(&cy, "momen", "info", format!("Memakai hasil riset. {}{}", hint.text, hint.seconds.map(|x| format!(" Panjang klip diarahkan ke sekitar {x:.0} detik.")).unwrap_or_default()));
    }
    if !hint.hook.is_empty() {
        ctx.say(&cy, "momen", "info", "Hasil riset pembuka ikut dipakai untuk menentukan tiga detik pertama");
    }
    // Folder kerja sendiri: automation lain bisa menyusun rencana pada saat yang sama.
    let desk = s.work_dir.join("rencana").join(&cy);
    let made = timeline::plan(s, &desk, &transcript, &PlanRequest {
        source_id: &entry.id, title: &entry.title, channel: &ch.name, topic: ch.is_topic(), rule: &ch.rule, anchor: None, media_duration, hint: Some(&hint),
    })
    .await;
    let _ = std::fs::remove_dir_all(&desk);
    let (plan, note) = made?;
    let path = match &source {
        MediaSource::Local(p) => Some(p.to_string_lossy().into_owned()),
        _ => None,
    };
    let id = {
        let db = db!(ctx);
        db.run_event(run, RunStatus::Planning, &format!("Timeline disusun: {note}"))?;
        for g in &plan.segments {
            db.flow(&cy, "momen", "info", &format!("{} {}–{}", g.role.label(), clock(g.start), clock(g.end)))?;
        }
        db.flow(&cy, "momen", "ok", &format!("Momen ditemukan dalam {} ({note}).{}{}", took(t), on_video(&plan), opening_note(&plan)))?;
        db.create_clip(Some(run), "auto", Some(&entry.id), Some(&ch.id), path.as_deref(), &serde_json::to_string(&plan)?)?
    };
    save_transcript(s, id, &transcript)?;
    Ok(id)
}

fn on_video(p: &Plan) -> String {
    if p.hook.is_empty() { " Tanpa teks judul di video".into() } else { format!(" Judul di video: \"{}\"", p.hook) }
}

fn opening_note(p: &Plan) -> String {
    match (crate::learn::style_name(&p.opening), p.teaser) {
        ("", _) => String::new(),
        (n, Some((a, b))) => format!(". Pembuka: {} selama {:.1} detik", n.to_lowercase(), b - a),
        (n, _) => format!(". Pembuka: {}", n.to_lowercase()),
    }
}

pub(crate) fn save_transcript(s: &Settings, clip: i64, t: &Transcript) -> Result<()> {
    let d = clip_dir(s, clip);
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join("transkrip.json"), serde_json::to_vec(t)?)?;
    Ok(())
}

/// Letak kamera wajah: dicari di komputer ini dulu, lalu AI bila tidak yakin, lalu sudut dari pengaturan channel.
pub(crate) async fn face(ctx: &Ctx, clip: i64, video: &Path, plan: &Plan, corner: &str, dir: &Path) -> Result<Option<crate::facecam::Cam>> {
    let known = dir.join("wajah.json");
    if let Some(c) = std::fs::read(&known).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        return Ok(c);
    }
    let fallback = crate::facecam::from_corner(corner);
    // Sembilan cuplikan yang tersebar rata di potongan yang dipakai.
    let total = plan.content_seconds();
    let spread: Vec<f64> = (0..9).filter_map(|k| {
        let mut left = total * (k as f64 + 0.5) / 9.0;
        plan.segments.iter().find_map(|g| { let d = g.end - g.start; if left <= d { Some(g.start + left) } else { left -= d; None } })
    }).collect();
    let mut unsure = None;
    match crate::facecam::local(&ctx.settings, video, &spread).await {
        Ok(Some((c, part))) if part >= 0.5 => {
            std::fs::write(known, serde_json::to_vec(&Some(c))?)?;
            return Ok(Some(c));
        }
        Ok(x) => unsure = x.map(|x| x.0),
        Err(e) => tracing::warn!("facecam lokal: {e:#}"),
    }
    let fallback = unsure.or(fallback);
    if !ctx.settings.ai_planner {
        return Ok(fallback);
    }
    let n = plan.segments.len();
    let mut at: Vec<f64> = [0, n / 2, n.saturating_sub(1)].iter().filter_map(|i| plan.segments.get(*i)).map(|g| (g.start + g.end) / 2.0).collect();
    at.dedup();
    match crate::facecam::detect(&ctx.settings, video, &at, &dir.join("wajah")).await {
        Ok(c) => {
            std::fs::write(known, serde_json::to_vec(&c)?)?;
            Ok(c)
        }
        Err(e) => {
            db!(ctx).set_clip_status(clip, ClipStatus::Rendering, &format!("Facecam tidak ketemu di komputer dan AI belum bisa ditanya: {e:#}"))?;
            Ok(fallback)
        }
    }
}

/// Potongan rekaman asli untuk satu klip dan detik awalnya di live. Unduhan yang sudah lengkap dipakai lagi.
pub(crate) async fn source_video(ctx: &Ctx, cy: &str, row: &crate::db::ClipRow, plan: &Plan, source: Option<&crate::model::SourceEntry>, ch: Option<&crate::config::ChannelConfig>, video: PathBuf) -> Result<(PathBuf, f64)> {
    let s = &ctx.settings;
    let t = std::time::Instant::now();
    let (a, b) = plan.span().context("rencana kosong")?;
    let from = (a - 1.0).max(0.0);
    // Potongan yang sudah lengkap dipakai lagi, supaya melanjutkan klip tidak mengunduh ulang.
    let ready = render::probe(s, &video).await.is_ok_and(|i| (i.duration - (b + 1.0 - from)).abs() < 0.5);
    ctx.say(cy, "unduh", "mulai", if ready { "Potongan video sudah ada, dipakai lagi".into() } else {
        format!("Mengambil bagian {}–{} saja, bukan seluruh live", clock(from), clock(b + 1.0))
    });
    match &row.source_path {
        _ if ready => {}
        Some(p) => render::normalize_span(s, Path::new(p), from, b + 1.0, &video).await?,
        None => {
            let (e, ch) = (source.context("sumber hilang")?, ch.context("channel hilang")?);
            let raw = video.with_file_name(if video.ends_with("sumber.mp4") { "unduhan.mp4".into() } else { format!("unduhan-{}.mp4", row.id) });
            let access = MediaAccess::new(s);
            match access.media_for(&e.id, ch).context("media tidak lagi diizinkan")? {
                MediaSource::Local(p) => render::normalize_span(s, &p, from, b + 1.0, &video).await?,
                MediaSource::Remote { url } => {
                    let _ = std::fs::remove_file(&raw);
                    access.fetch_section(&url, from, b + 1.0, &raw).await?;
                    render::normalize_span(s, &raw, 0.0, b + 1.0 - from, &video).await?;
                }
            }
        }
    }

    let mb = std::fs::metadata(&video).map(|m| m.len() / 1_000_000).unwrap_or(0);
    ctx.say(cy, "unduh", "ok", format!("Video siap, {mb} MB ({})", took(t)));
    Ok((video, from))
}

/// Render klip yang rencananya sudah tersimpan. Dipakai untuk putaran baru, klip manual, dan pemulihan.
pub async fn produce(ctx: &Ctx, clip: i64) -> Result<()> {
    let s = &ctx.settings;
    let row = db!(ctx).clip(clip)?.context("klip tidak ditemukan")?;
    if row.kind == crate::long::KIND {
        return crate::long::produce(ctx, &row).await;
    }
    let manual = row.kind == "manual";
    let plan: Plan = serde_json::from_str(row.plan_json.as_deref().context("rencana klip hilang")?)?;
    if plan.by_agent && s.ai_planner {
        // Agent yang membuatnya sudah menentukan semuanya, juga saat klip ini dilanjutkan setelah aplikasi dibuka lagi.
        let own = Ctx { db: ctx.db.clone(), discovery: ctx.discovery.clone(), settings: Settings { ai_planner: false, ..s.clone() }, shared: ctx.shared.clone() };
        return Box::pin(produce(&own, clip)).await;
    }
    if let Some(b) = plan.brief.as_ref().filter(|b| s.brief.as_ref() != Some(b)) {
        // Juga saat klipnya dilanjutkan nanti: batas durasi dan mereknya ikut brief.
        let own = Ctx { db: ctx.db.clone(), discovery: ctx.discovery.clone(), settings: b.settings(s), shared: ctx.shared.clone() };
        return Box::pin(produce(&own, clip)).await;
    }
    let dir = clip_dir(s, clip);
    let transcript: Transcript = match std::fs::read(dir.join("transkrip.json")) {
        Ok(b) => serde_json::from_slice(&b)?,
        Err(_) => Transcript::default(),
    };
    let (source, ch) = {
        let db = db!(ctx);
        let e = row.source_id.as_deref().map(|i| db.source(i)).transpose()?.flatten();
        (e, clip_channel(s, &row))
    };
    let note = |st: ClipStatus, m: &str| db!(ctx).set_clip_status(clip, st, m);
    note(ClipStatus::Rendering, "Menyiapkan media")?;
    let cy = crate::db::cycle(row.run_id, clip);

    let (a, b) = plan.span().context("rencana kosong")?;
    let (video, from) = source_video(ctx, &cy, &row, &plan, source.as_ref(), ch.as_ref(), dir.join("sumber.mp4")).await?;

    ctx.say(&cy, "teks", "mulai", "Menyusun judul, deskripsi, dan tagar");
    let ai = s.etaklip_renderer_command.trim().is_empty() && crate::anim::active(s).await;
    // Suara pembuka hanya untuk teks yang memang akan dipakai.
    let hook_voice = if ai && copywriting::generic(&plan.hook) { None } else { match voice::synthesize_hook(s, &plan.hook, &dir).await {
        Ok(v) => {
            if v.is_some() {
                ctx.say(&cy, "teks", "info", "Suara pembuka dibuat dengan VoxCPM2");
            }
            v
        }
        Err(e) => {
            ctx.say(&cy, "teks", "info", format!("Pembuka memakai teks saja: {e:#}"));
            note(ClipStatus::Rendering, &format!("Hook memakai teks saja: {e:#}"))?;
            None
        }
    } };

    let title = source.as_ref().map(|e| e.title.as_str()).unwrap_or("");
    let name = ch.as_ref().map(|c| c.name.as_str()).unwrap_or("Klip");
    let research = if s.seo_research_enabled && !manual && matches!(ctx.discovery, Discovery::YtDlp { .. }) {
        let live = research(ctx, &seo::query_for(title, name)).await;
        // Digabung dengan yang sudah dipelajari selama jeda.
        seo::merge(live, row.channel_id.as_deref().and_then(|c| crate::learn::research(&db!(ctx), c)))
    } else {
        None
    };
    // Hanya riset yang cocok dengan isi klip yang dipakai, supaya judulnya tidak menipu.
    let about = format!("{title} {name} {} {}", ch.as_ref().map(|c| c.hashtags.join(" ")).unwrap_or_default(), transcript.text_between(a, b));
    let research = research.map(|r| seo::relevant(&r, &about));
    note(ClipStatus::Rendering, "Merender")?;
    let mut local = plan.shifted(from);
    let words = transcript.shifted(from).words;
    // Tanpa transkrip tidak diketahui mana yang penting, jadi klip dibiarkan utuh.
    if !words.is_empty() {
        let quiet = crate::fx::silences(s, &video.to_string_lossy(), 0.0, b + 1.0 - from, 1.5).await.unwrap_or_default();
        let before = local.content_seconds();
        timeline::tighten(&mut local, &words, &quiet, s.min_content_seconds, true);
        timeline::quick_start(&mut local, &words, s.min_content_seconds);
        ctx.say(&cy, "sunting", "mulai", {
            let jumps = local.segments.windows(2).filter(|w| w[1].start - w[0].end > 0.05).count();
            format!("Momen dibiarkan mengalir: {:.0} detik, {jumps} lompatan{}", local.content_seconds(), if before - local.content_seconds() > 0.5 { format!(", {:.0} detik kosong di pembuka dibuang", before - local.content_seconds()) } else { String::new() })
        });
        // Beri napas setelah kata terakhir, selama belum masuk kalimat berikutnya.
        if let Some(l) = local.segments.last_mut() {
            let next = words.iter().map(|w| w.start).find(|w| *w >= l.end - 0.05).unwrap_or(f64::INFINITY);
            l.end = (l.end + 0.6).min(next.max(l.end));
        }
    }
    if let Some(b) = &s.brief {
        ctx.say(&cy, "sunting", "info", format!("Mengikuti brief {}", b.name));
        if let Some((x, y)) = local.teaser && !b.fits(local.content_seconds() + y - x) {
            local.teaser = None;
        }
    }
    let upright = s.brief.as_ref().is_none_or(|b| b.vertical());
    let path = |p: &str| Some(PathBuf::from(p)).filter(|p| !p.as_os_str().is_empty() && p.exists());
    let turn = ctx.heavy(&cy, "sunting").await;
    // Susunan wajah di atas gameplay hanya pas di video tegak.
    let cam = if upright { face(ctx, clip, &video, &local, ch.as_ref().map(|c| c.facecam.as_str()).unwrap_or(""), &dir).await? } else { None };
    ctx.say(&cy, "sunting", "info", match cam {
        _ if !upright => "Gambar dipakai penuh karena rasio dari brief tidak tegak",
        Some(_) => "Wajah ditemukan: ditaruh di atas, gameplay di bawah",
        None => "Kamera wajah tidak ada, gambar dipakai penuh",
    });
    let end_sfx = match crate::sfx::resolve(s, clip as u64).await {
        Ok(x) => x,
        Err(e) => {
            note(ClipStatus::Rendering, &format!("Tanpa efek suara penutup: {e:#}"))?;
            None
        }
    };
    // Menunggu AI tidak menahan giliran automation lain.
    drop(turn);
    let mut job = render::RenderJob {
        video,
        plan: local,
        words,
        cam,
        end_sfx,
        hook_voice,
        watermark_text: s.watermark_text.clone(),
        watermark_image: path(&s.watermark_path),
        seed: clip as u64,
        outro_video: path(&s.outro_path),
        output: PathBuf::new(),
        work: dir.clone(),
    };
    ctx.say(&cy, "sunting", "info", format!("Efek suara penutup: {}", job.end_sfx.as_ref().and_then(|x| x.0.file_stem()).map(|x| {
        // Nama berkas olahan memuat ukuran dan waktu; pengguna cukup melihat nama suaranya.
        x.to_string_lossy().split('-').filter(|p| !p.chars().all(|c| c.is_ascii_digit()) && !["m4a", "mp3", "wav", "ogg"].contains(p)).collect::<Vec<_>>().join(" ")
    }).unwrap_or_else(|| "tidak dipakai".into())));
    let mut plan = plan;
    let mut ready = None;
    if s.etaklip_renderer_command.trim().is_empty() {
        let mut doc = render::doc_from_job(s, &job).await?;
        let body = |d: &crate::editor::Doc| d.video.iter().filter(|v| std::path::absolute(&job.video).is_ok_and(|p| p.to_string_lossy() == v.src)).map(|v| v.start + v.dur).fold(0.0, f64::max);
        if let Some(b) = &s.brief {
            if let Some(c) = b.canvas() {
                (doc.w, doc.h) = c;
            }
            if b.ratio == "16:9" {
                doc.video.iter_mut().filter(|v| v.look == crate::editor::Look::Framed).for_each(|v| (v.look, v.zoom) = (crate::editor::Look::Cover, 1.0));
            }
            let end = body(&doc);
            b.stamp(&mut doc, end);
        }
        if ai {
            polish(ctx, clip, &cy, &mut doc, &mut plan, &job, &About { live: title, channel: name, id: row.channel_id.as_deref().unwrap_or(""), research: research.as_ref() }).await?;
        }
        if let Some(b) = &s.brief {
            let end = body(&doc);
            b.stamp(&mut doc, end);
        }
        ready = Some(doc);
    }
    let mut copy = copywriting::build(&plan, title, name, row.source_id.as_deref(), ch.as_ref().map(|c| &c.hashtags[..]).unwrap_or(&[]));
    if let Some(r) = &research {
        let written = plan.title.is_some().then(|| copy.title.clone());
        seo::optimize(&mut copy, r, &about);
        // Judul dari AI atau pengguna tidak ditempeli kata kunci.
        if let Some(t) = written {
            copy.title = t;
        }
    }
    if let Some(b) = &s.brief {
        b.dress_copy(&mut copy);
    }

    ctx.say(&cy, "teks", "ok", format!("{} {}{}", copy.title, copy.hashtags.join(" "), if research.is_some() { " (dibantu riset kata kunci YouTube)" } else { "" }));
    if let Some(r) = &research {
        let l = seo::used(&copy, r);
        ctx.say(&cy, "teks", "info", if l.is_empty() { "Tidak ada kata kunci riset yang cocok dengan isi klip ini, jadi tidak dipaksakan".into() } else { format!("Dari riset, yang masuk ke judul, deskripsi, dan hashtag: {}", l.join(", ")) });
    }
    job.output = output_path(s, &copy.title, clip);
    let _turn = ctx.heavy(&cy, "sunting").await;
    let t = std::time::Instant::now();
    ctx.say(&cy, "sunting", "info", "Merender judul, subtitle kinetik, zoom, dan penutup");
    let (info, engine, doc) = match ready {
        Some(doc) => {
            let (i, e) = render::render_doc(s, &doc, job.watermark_image.as_deref(), &job.output, &job.work).await?;
            (i, e, doc)
        }
        None => render::render(s, &job).await?,
    };
    ctx.say(&cy, "sunting", "ok", format!("{} potongan video, {} teks, {} suara, selesai dalam {} ({engine})", doc.video.len(), doc.text.len(), doc.audio.len(), took(t)));
    ctx.say(&cy, "cek", "ok", format!("Lolos: {}×{}, {:.0} fps, {} dan {}, {:.0} detik", info.width, info.height, info.fps, info.video_codec.to_uppercase(),
        info.audio_codec.as_deref().unwrap_or("tanpa suara").to_uppercase(), info.duration));
    let report = seo::score(&copy.title, &plan.hook, &copy.description, &copy.hashtags, info.duration, research.as_ref());

    let thumbs = if crate::upload::regular(&info) { crate::thumbnail::auto(ctx, &cy, clip, &doc, &plan.hook, &copy.title).await } else { None };

    let db = db!(ctx);
    if let Some(l) = thumbs {
        crate::thumbnail::save(&db, clip, &l)?;
    }
    db.set_clip_output(clip, &job.output.to_string_lossy(), info.duration, &copy.title, &copy.description, &copy.hashtags.join(" "))?;
    db.set_clip_doc(clip, &doc)?;
    db.set_clip_seo(clip, &report)?;
    db.flow(&cy, "cek", "ok", &format!("Disimpan: {}", job.output.display()))?;
    if manual {
        db.set_clip_status(clip, ClipStatus::Exported, &format!("Diekspor lokal ({engine}, {:.0} dtk)", info.duration))?;
        return Ok(());
    }
    if let Some(e) = &source {
        db.record_usage(e, "openklip")?;
        db.mark_channel_turn(&e.channel_id)?;
    }
    if let Some(b) = &plan.brief {
        let l = b.check(&doc, info.duration, &copy.title, &copy.description, &copy.hashtags.join(" "));
        let bad: Vec<&str> = l.iter().filter(|c| c.ok == Some(false)).map(|c| c.label.as_str()).collect();
        db.flow(&cy, "cek", if bad.is_empty() { "ok" } else { "salah" }, &if bad.is_empty() { format!("Sesuai brief {}: {} syarat terpenuhi", b.name, l.iter().filter(|c| c.ok == Some(true)).count()) } else { format!("Belum sesuai brief {}: {}", b.name, bad.join("; ")) })?;
    }
    db.set_clip_status(clip, ClipStatus::Ready, &format!("Lolos pemeriksaan ({engine}, {:.0} dtk)", info.duration))?;
    if row.kind == URL_KIND {
        db.flow(&cy, "posting", "info", "Klip ini tidak diposting sendiri. Tonton dulu, lalu pencet Posting.")?;
        if let Some(r) = row.run_id {
            db.set_run_status(r, RunStatus::ClipReady, "Klip siap ditonton")?;
        }
        return Ok(());
    }
    db.flow(&cy, "posting", "mulai", if s.publishing_enabled { "Memasukkan klip ke antrean posting" } else { "Posting otomatis dimatikan, klip hanya disimpan di komputer" })?;
    let queued = if s.publishing_enabled { publish::enqueue(&db, &s.for_automation(&db.clip_automation(clip)?), clip)? } else { vec![] };
    if !queued.is_empty() {
        db.flow(&cy, "posting", "info", &format!("Tujuan: {}", queued.iter().map(|p| publish::platform_label(p)).collect::<Vec<_>>().join(", ")))?;
        db.set_clip_status(clip, ClipStatus::Queued, &format!("Diantrekan ke {} tujuan", queued.len()))?;
    }
    if let Some(r) = row.run_id {
        if queued.is_empty() {
            db.set_run_status(r, RunStatus::ClipReady, "Klip siap, posting otomatis belum aktif")?;
        } else {
            db.set_run_status(r, RunStatus::Queued, &format!("Klip siap dan diantrekan ke {} tujuan", queued.len()))?;
        }
    }
    Ok(())
}

struct About<'a> {
    live: &'a str,
    channel: &'a str,
    id: &'a str,
    research: Option<&'a seo::Research>,
}

/// AI pengguna memoles draf dari template lewat alat edit OpenKlip, dan menulis semua teksnya.
#[allow(clippy::too_many_arguments)]
async fn polish(ctx: &Ctx, clip: i64, cy: &str, doc: &mut crate::editor::Doc, plan: &mut Plan, job: &render::RenderJob, about: &About<'_>) -> Result<()> {
    let s = &ctx.settings;
    let t = std::time::Instant::now();
    let (past, hint) = {
        let db = db!(ctx);
        (crate::studio::past(&db, clip)?, crate::learn::hint(&db, s, about.id))
    };
    let content = job.plan.content_seconds();
    let extra = doc.duration() - content;
    let head = render::headline(&plan.hook, 1.0, job.cam.is_some()).text;
    let own_hook = (plan.own_hook || job.hook_voice.is_some()).then(|| plan.hook.clone()).filter(|h| !h.trim().is_empty());
    let own_title = plan.title.clone().filter(|_| plan.own_title);
    let words = about.research.map(|r| r.keywords.iter().take(10).map(|k| k.text.clone()).chain(r.hashtags.iter().take(8).cloned()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let study = [
        if words.is_empty() { String::new() } else { format!("Kata kunci dan hashtag yang dicari orang dan cocok dengan klip ini: {words}") },
        hint.text, hint.hook, crate::saran::block_for(s, about.channel),
    ].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n");
    let fixed = [own_hook.as_ref().map(|h| format!("- hook sudah ditentukan, pakai persis: {h}\n")), own_title.as_ref().map(|h| format!("- title sudah ditentukan, pakai persis: {h}\n"))].into_iter().flatten().collect();
    let task = crate::studio::Task {
        settings: s.clone(),
        title: doc.text.iter().find(|x| !head.is_empty() && x.text == head).map(|x| x.id),
        src: std::path::absolute(&job.video)?.to_string_lossy().into_owned(),
        research: about.research.cloned(),
        min: s.brief.as_ref().map(|b| b.min).filter(|x| *x > 0.0).unwrap_or(s.min_content_seconds.min(content) + extra - 0.5),
        max: s.brief.as_ref().map(|b| b.max).filter(|x| *x > 0.0).unwrap_or(s.max_content_seconds.max(content) + extra + 0.5),
        doc: doc.clone(),
        own_hook, own_title, past,
    };
    ctx.say(cy, "sunting", "info", "AI mulai mengedit: melihat gambar dan transkrip, lalu memoles potongan, zoom, efek, dan teksnya");
    let brief = crate::studio::Brief { live: about.live, channel: about.channel, hook: &plan.hook, title: plan.title.as_deref().unwrap_or(""), study, fixed };
    let tries = format!("ai_edit:{clip}");
    match crate::studio::edit(&job.work.join("ai"), task, &brief).await {
        Ok((e, by)) => {
            let db = db!(ctx);
            db.set_state(&tries, "0")?;
            db.flow(cy, "sunting", "ok", &format!("Diedit {by} dalam {}: {} langkah. {}", took(t), e.edits, e.note))?;
            db.flow(cy, "teks", "info", &format!("Teks di video dari {by}: \"{}\"", e.hook))?;
            (plan.hook, plan.title, plan.description, plan.hashtags) = (e.hook, Some(e.title), Some(e.description), e.hashtags);
            db.conn.execute("UPDATE clips SET plan_json=?2 WHERE id=?1", rusqlite::params![clip, serde_json::to_string(plan)?])?;
            *doc = e.doc;
            Ok(())
        }
        Err(e) if e.is::<crate::anim::Waiting>() => Err(e),
        Err(e) => {
            let good = |x: &str| !x.trim().is_empty() && !copywriting::generic(x);
            // Momen dan teksnya sudah tulisan AI, jadi drafnya layak dipakai walau belum dipoles.
            if good(&plan.hook) && plan.title.as_deref().is_some_and(good) && plan.description.as_deref().is_some_and(good) && !task_copies(ctx, clip, plan)? {
                ctx.say(cy, "sunting", "salah", format!("AI belum berhasil memoles klip ini ({e:#}). Dipakai draf dengan momen dan teks dari AI."));
                return Ok(());
            }
            let n: u32 = db!(ctx).get_state(&tries)?.and_then(|x| x.parse().ok()).unwrap_or(0) + 1;
            db!(ctx).set_state(&tries, &n.to_string())?;
            if n >= 3 { Err(e.context("AI sudah tiga kali gagal mengedit klip ini")) } else { Err(crate::anim::Waiting(format!("AI belum berhasil mengedit klip ini: {e:#}")).into()) }
        }
    }
}

/// Teks rencananya mirip klip sebelumnya.
fn task_copies(ctx: &Ctx, clip: i64, plan: &Plan) -> Result<bool> {
    let past = crate::studio::past(&db!(ctx), clip)?;
    Ok([Some(&plan.hook), plan.title.as_ref()].into_iter().flatten().any(|x| past.iter().any(|p| copywriting::similar(p, x))))
}

/// Klip yang belum jadi: menunggu AI, atau gagal.
pub(crate) fn unfinished(ctx: &Ctx, clip: i64, run: Option<i64>, e: &anyhow::Error) -> Result<()> {
    let db = db!(ctx);
    let m = format!("{e:#}");
    let wait = e.downcast_ref::<crate::anim::Waiting>().is_some();
    db.set_clip_status(clip, if wait { ClipStatus::Waiting } else { ClipStatus::Failed }, &m)?;
    if wait {
        db.flow(&crate::db::cycle(run, clip), "tunggu", "info", &format!("Klip {clip} menunggu AI, nanti dilanjutkan sendiri. {m}"))?;
    }
    if let Some(r) = run {
        db.set_run_status(r, if wait { RunStatus::Waiting } else { RunStatus::Failed }, &m)?;
    }
    Ok(())
}

/// Klip yang menunggu AI didahulukan, termasuk antrean lama yang teksnya masih kalimat bawaan dan belum terkirim.
async fn resume(ctx: &Ctx, run: i64) -> Result<Option<i64>> {
    let mine = &ctx.settings.automation;
    let row = {
        let db = db!(ctx);
        let mut l = db.clips_with_status(ClipStatus::Waiting)?;
        for c in db.clips_with_status(ClipStatus::Queued)?.into_iter().filter(|c| c.kind == "auto") {
            let hook = c.plan_json.as_deref().and_then(|p| serde_json::from_str::<Plan>(p).ok()).map(|p| p.hook).unwrap_or_default();
            let sent: i64 = db.conn.query_row("SELECT COUNT(*) FROM publications WHERE clip_id=?1 AND (status<>'queued' OR submitted_at IS NOT NULL)", [c.id], |r| r.get(0))?;
            if sent == 0 && copywriting::generic(&hook) && c.title.as_deref().is_some_and(copywriting::generic) {
                l.push(c);
            }
        }
        let mut pick = None;
        for c in l {
            if matches!(c.kind.as_str(), "manual" | URL_KIND) || db.clip_automation(c.id)? == *mine {
                pick = Some(c);
                break;
            }
        }
        // Diambil selagi database terkunci, supaya tidak dikerjakan dua automation.
        if let Some(c) = &pick {
            db.set_clip_status(c.id, ClipStatus::Rendering, "Dilanjutkan: AI sudah bisa dipakai")?;
            db.set_run_status(run, RunStatus::Rendering, &format!("Melanjutkan klip {} yang menunggu AI", c.id))?;
            db.flow(&format!("r{run}"), "pilih", "ok", &format!("Klip {} menunggu AI, jadi diselesaikan dulu sebelum mencari yang baru", c.id))?;
        }
        pick
    };
    let Some(c) = row else { return Ok(None) };
    if let Err(e) = produce(ctx, c.id).await {
        unfinished(ctx, c.id, c.run_id, &e)?;
        return Err(e);
    }
    db!(ctx).set_run_status(run, RunStatus::ClipReady, &format!("Klip {} selesai", c.id))?;
    Ok(Some(c.id))
}

/// saran.md yang gagal ditulis tidak boleh menghentikan pembuatan klip.
fn refresh_advice(ctx: &Ctx) {
    if let Err(e) = crate::saran::refresh(&db!(ctx), &ctx.settings) {
        tracing::warn!("saran.md: {e:#}");
    }
}

/// Riset kata kunci dengan cache 24 jam. Kegagalan tidak menghentikan pembuatan klip.
pub async fn research(ctx: &Ctx, query: &str) -> Option<seo::Research> {
    let key = format!("seo:{query}");
    if let Some(r) = db!(ctx).get_state(&key).ok().flatten().and_then(|r| serde_json::from_str::<seo::Research>(&r).ok())
        && r.at.map(|t| Utc::now() - t < Duration::hours(24)).unwrap_or(false)
    {
        return Some(r);
    }
    match seo::research(&ctx.settings.ytdlp_path, query).await {
        Ok(r) => {
            let _ = db!(ctx).set_state(&key, &serde_json::to_string(&r).ok()?);
            Some(r)
        }
        Err(e) => {
            tracing::warn!("riset SEO: {e:#}");
            None
        }
    }
}

pub fn output_path(s: &Settings, title: &str, clip: i64) -> PathBuf {
    let mut slug: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug: String = slug.trim_matches('-').chars().take(50).collect();
    s.output_dir.join(format!("{}-{clip}-{}.mp4", chrono::Local::now().format("%Y%m%d"), slug.trim_matches('-')))
}

/// Klip manual dari berkas lokal: ekspor saja, tanpa tugas publikasi.
pub async fn manual(ctx: &Ctx, r: &ManualRequest) -> Result<i64> {
    let s = &ctx.settings;
    let duration = render::probe(s, &r.path).await?.duration;
    if r.at < 0.0 || r.at >= duration {
        bail!("timestamp berada di luar video (panjang video {:.0} detik)", duration);
    }
    let lim = Limits::from_settings(s);
    if duration < lim.min {
        bail!("video terlalu pendek, minimal {:.0} detik", lim.min);
    }
    let stem = r.path.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string();
    let sub = r.transcript.clone().or_else(|| r.path.parent().and_then(|d| media::find_by_stem(d, &stem, media::SUB_EXT)));
    let (mut plan, transcript) = match sub {
        Some(p) => {
            let t = media::load_transcript(&p)?;
            let req = PlanRequest {
                source_id: &stem, title: &stem, channel: "", topic: false, rule: &ChannelRule::General, anchor: Some(r.at), media_duration: Some(duration), hint: None,
            };
            (timeline::plan(s, &s.work_dir.join("rencana"), &t, &req).await?.0, t)
        }
        None => match listen(s, &r.path, r.at - lim.max, r.at + lim.max).await {
            Ok(t) if !t.words.is_empty() => {
                let req = PlanRequest {
                    source_id: &stem, title: &stem, channel: "", topic: false, rule: &ChannelRule::General, anchor: Some(r.at), media_duration: Some(duration), hint: None,
                };
                match timeline::plan(s, &s.work_dir.join("rencana"), &t, &req).await {
                    Ok((p, _)) => (p, t),
                    Err(e) if e.is::<crate::anim::Waiting>() => return Err(e),
                    Err(_) => (plan_without_transcript(r.at, duration, &lim), t),
                }
            }
            _ => (plan_without_transcript(r.at, duration, &lim), Transcript::default()),
        },
    };
    if !r.hook.trim().is_empty() {
        plan.hook = r.hook.trim().into();
        plan.own_hook = true;
    }
    plan.own_title = !r.title.trim().is_empty();
    if plan.own_title {
        plan.title = Some(r.title.trim().into());
    }
    plan.title.get_or_insert(stem);
    plan.brief = s.brief.clone();
    let id = db!(ctx).create_clip(None, "manual", None, None, Some(&r.path.to_string_lossy()), &serde_json::to_string(&plan)?)?;
    save_transcript(s, id, &transcript)?;
    if let Err(e) = produce(ctx, id).await {
        unfinished(ctx, id, None, &e)?;
        return Err(e);
    }
    Ok(id)
}

/// Kanal sebuah klip. Video dari URL yang ditempel sudah dipastikan boleh dipakai oleh pengguna saat membuatnya.
pub(crate) fn clip_channel(s: &Settings, row: &crate::db::ClipRow) -> Option<ChannelConfig> {
    let id = row.channel_id.as_deref()?;
    let known = s.channel(id).cloned();
    if row.kind != URL_KIND {
        return known;
    }
    let ch = known.unwrap_or_else(|| ChannelConfig {
        id: id.into(), name: id.strip_prefix(URL_CHANNEL).filter(|n| !n.is_empty()).unwrap_or("YouTube").into(), url: String::new(),
        rule: ChannelRule::General, media_policy: MediaPolicy::YtDlpAllowed, enabled: true, hashtags: vec![], facecam: String::new(),
    });
    Some(ChannelConfig { media_policy: MediaPolicy::YtDlpAllowed, ..ch })
}

/// Klip dari satu alamat video, terpisah dari pencarian otomatis. Tidak pernah diposting tanpa tombol Posting.
pub async fn from_url(ctx: &Ctx, id: &str, at: Option<f64>) -> Result<i64> {
    let run = db!(ctx).create_run(URL_KIND)?;
    let (cy, t) = (format!("r{run}"), std::time::Instant::now());
    ctx.say(&cy, "mulai", "ok", "Membuat klip dari alamat video yang kamu tempel");
    let r = url_clip(ctx, run, id, at).await;
    match &r {
        Ok(k) => ctx.say(&cy, "selesai", "ok", format!("Selesai dalam {}. Klip {k} siap.", took(t))),
        Err(e) => {
            ctx.say(&cy, "selesai", "salah", format!("Berhenti setelah {}: {e:#}", took(t)));
            db!(ctx).set_run_status(run, RunStatus::Failed, &format!("{e:#}"))?;
        }
    }
    r
}

/// Video dari alamat yang ditempel, sudah dibaca ucapannya.
pub(crate) struct Watched {
    pub entry: SourceEntry,
    pub transcript: Transcript,
    pub duration: Option<f64>,
    pub name: String,
    pub rule: ChannelRule,
    pub hint: crate::learn::Hint,
    pub local: Option<PathBuf>,
}

pub(crate) async fn watch(ctx: &Ctx, cy: &str, id: &str, at: Option<f64>) -> Result<Watched> {
    let s = &ctx.settings;
    ctx.say(cy, "pindai", "mulai", "Membaca data video");
    // Video dari kanal yang sudah dikenal tetap memakai aturan kanalnya.
    let known = db!(ctx).source(id)?.filter(|e| s.channel(&e.channel_id).is_some());
    let base = known.unwrap_or_else(|| SourceEntry {
        id: id.into(), channel_id: URL_CHANNEL.into(), title: String::new(), views: None, likes: None, ended_at: None, duration_s: None,
        live_status: None, has_transcript: None, verified: false, list_index: 0,
    });
    let entry = ctx.discovery.verify(&base).await.context("video tidak bisa dibuka. Pastikan alamatnya benar dan videonya publik")?;
    if matches!(entry.live_status.as_deref(), Some("is_live" | "is_upcoming")) {
        bail!("live ini belum selesai. Coba lagi setelah selesai.");
    }
    let lim = Limits::from_settings(s);
    if let Some(d) = entry.duration_s {
        if d < lim.min {
            bail!("video terlalu pendek, minimal {:.0} detik", lim.min);
        }
        if at.is_some_and(|a| a >= d) {
            bail!("menitnya di luar video (panjang video {})", clock(d));
        }
    }
    db!(ctx).upsert_source(&entry)?;
    ctx.say(cy, "pindai", "ok", format!("Video: {}", entry.title));

    ctx.say(cy, "momen", "mulai", "Membaca ucapan di video");
    let access = MediaAccess::new(s);
    let local = media::find_by_stem(&s.media_library_dir, id, media::VIDEO_EXT);
    let mut transcript = match access.transcript(id).await {
        Ok(t) if !t.cues.is_empty() => t,
        _ => hear(ctx, cy, &entry, local.as_deref(), at, &lim).await?,
    };
    if transcript.words.is_empty() && transcript.cues.is_empty() {
        transcript = Transcript::default();
    }
    let duration = match &local {
        Some(p) => Some(render::probe(s, p).await?.duration),
        None => entry.duration_s,
    };
    let name = entry.channel_id.strip_prefix(URL_CHANNEL).map(String::from).or_else(|| s.channel(&entry.channel_id).map(|c| c.name.clone())).unwrap_or_default();
    let rule = s.channel(&entry.channel_id).map(|c| c.rule.clone()).unwrap_or(ChannelRule::General);
    let mut hint = crate::learn::hint(&db!(ctx), s, &entry.channel_id);
    if at.is_some() {
        hint.seconds = None; // panjangnya mengikuti menit yang dipilih pengguna
    }
    if s.seo_research_enabled && matches!(ctx.discovery, Discovery::YtDlp { .. }) {
        crate::learn::with_topic(&mut hint, research(ctx, &seo::query_for(&entry.title, &name)).await.as_ref());
    }
    refresh_advice(ctx);
    Ok(Watched { entry, transcript, duration, name, rule, hint, local })
}

async fn url_clip(ctx: &Ctx, run: i64, id: &str, at: Option<f64>) -> Result<i64> {
    let s = &ctx.settings;
    let cy = format!("r{run}");
    let lim = Limits::from_settings(s);
    let v = watch(ctx, &cy, id, at).await?;
    ctx.say(&cy, "momen", "info", if at.is_some() { "Menyusun cerita di sekitar menit yang kamu pilih" } else { "Mencari satu momen utuh: awal, kejadian, penyelesaian, reaksi" });
    let made = timeline::plan(s, &s.work_dir.join("rencana"), &v.transcript, &PlanRequest {
        source_id: id, title: &v.entry.title, channel: &v.name, topic: v.entry.channel_id.starts_with(crate::config::TOPIC), rule: &v.rule, anchor: at, media_duration: v.duration, hint: Some(&v.hint),
    })
    .await;
    let mut plan = match (made, at, v.duration) {
        (Ok((p, _)), ..) => p,
        (Err(e), ..) if e.is::<crate::anim::Waiting>() => return Err(e),
        (Err(_), Some(a), Some(d)) => plan_without_transcript(a, d, &lim),
        (Err(e), ..) => return Err(e.context("belum ketemu momen yang utuh. Coba isi menit momennya")),
    };
    plan.brief = s.brief.clone();
    let clip = {
        let db = db!(ctx);
        for g in &plan.segments {
            db.flow(&cy, "momen", "info", &format!("{} {}–{}", g.role.label(), clock(g.start), clock(g.end)))?;
        }
        db.flow(&cy, "momen", "ok", &format!("Momen ditemukan.{}", on_video(&plan)))?;
        let clip = db.create_clip(Some(run), URL_KIND, Some(id), Some(&v.entry.channel_id), v.local.as_deref().map(|p| p.to_string_lossy()).as_deref(), &serde_json::to_string(&plan)?)?;
        db.set_run_selection(run, id, "Dipilih lewat alamat video", 1)?;
        db.set_run_status(run, RunStatus::Rendering, &format!("Merender klip dari: {}", v.entry.title))?;
        clip
    };
    save_transcript(s, clip, &v.transcript)?;
    if let Err(e) = produce(ctx, clip).await {
        unfinished(ctx, clip, None, &e)?;
        return Err(e.context("render klip"));
    }
    Ok(clip)
}

/// Video tanpa subtitle ditulis di komputer ini. Dari internet cukup suaranya yang diambil, hanya bagian yang perlu.
async fn hear(ctx: &Ctx, cy: &str, e: &SourceEntry, local: Option<&Path>, at: Option<f64>, lim: &Limits) -> Result<Transcript> {
    const LONGEST: f64 = 3600.0;
    let s = &ctx.settings;
    let total = e.duration_s.unwrap_or(f64::INFINITY);
    let (from, to) = match at {
        Some(a) => ((a - lim.max).max(0.0), (a + lim.max).min(total)),
        None if local.is_some() || total <= LONGEST => (0.0, total),
        None => bail!("video ini tidak punya subtitle dan terlalu panjang untuk didengarkan semua. Isi menit momennya, lalu coba lagi."),
    };
    ctx.say(cy, "momen", "info", "Subtitle tidak ada, jadi ucapannya didengarkan di komputer ini");
    let r = match local {
        Some(p) => listen(s, p, from, to).await,
        None => {
            let f = s.work_dir.join("subs").join(format!("{}-{from:.0}.suara.m4a", e.id));
            std::fs::create_dir_all(f.parent().unwrap())?;
            let r = async {
                MediaAccess::new(s).fetch_audio(&format!("https://www.youtube.com/watch?v={}", e.id), from, to, &f).await?;
                Ok(listen(s, &f, 0.0, f64::INFINITY).await?.shifted(-from))
            }
            .await;
            let _ = std::fs::remove_file(&f);
            r
        }
    };
    match r {
        Ok(t) => Ok(t),
        // Dengan menit yang sudah dipilih, klip tetap bisa dibuat tanpa subtitle.
        Err(x) if at.is_some() => {
            ctx.say(cy, "momen", "info", format!("Tanpa subtitle: {x:#}"));
            Ok(Transcript::default())
        }
        Err(x) => Err(x.context("video ini tidak punya subtitle")),
    }
}

async fn listened(s: &Settings, video: &Path, from: f64, to: f64) -> Result<(PathBuf, f64, f64)> {
    let total = render::probe(s, video).await?.duration;
    let (a, b) = (from.max(0.0), to.min(total));
    let stem = video.file_stem().and_then(|x| x.to_str()).unwrap_or("video");
    Ok((s.work_dir.join("subs").join(format!("{stem}-{a:.0}-{b:.0}.whisper.json")), a, b))
}

/// Transkrip seluruh video yang sudah pernah ditulis di komputer ini.
pub(crate) async fn heard(s: &Settings, video: &Path) -> Result<Option<Transcript>> {
    let (cache, ..) = listened(s, video, 0.0, f64::INFINITY).await?;
    Ok(std::fs::read(&cache).ok().and_then(|r| serde_json::from_slice(&r).ok()))
}

/// Tulis ucapan `[from,to]` dengan Whisper lokal. Hasilnya disimpan supaya video yang sama tidak diproses dua kali.
pub(crate) async fn listen(s: &Settings, video: &Path, from: f64, to: f64) -> Result<Transcript> {
    let (cache, a, b) = listened(s, video, from, to).await?;
    if let Some(t) = std::fs::read(&cache).ok().and_then(|r| serde_json::from_slice(&r).ok()) {
        return Ok(t);
    }
    let t = crate::fx::transcribe(s, &video.to_string_lossy(), a, b - a).await?;
    std::fs::create_dir_all(cache.parent().unwrap())?;
    std::fs::write(&cache, serde_json::to_vec(&t)?)?;
    Ok(t)
}

/// Tanpa transkrip, rentang diambil di sekitar timestamp: sepertiga sebelum, sisanya sesudah.
fn plan_without_transcript(at: f64, duration: f64, lim: &Limits) -> Plan {
    let len = lim.target.min(duration);
    let start = (at - len / 3.0).clamp(0.0, duration - len);
    let cut = |p: f64| start + len * p;
    let seg = |a: f64, b: f64, role: Role| Segment { start: cut(a), end: cut(b), role, emphasis: role == Role::Reaction };
    Plan {
        segments: vec![seg(0.0, 0.25, Role::Setup), seg(0.25, 0.6, Role::Action), seg(0.6, 0.8, Role::Resolution), seg(0.8, 1.0, Role::Reaction)],
        hook_frame_at: Some(at),
        ..Default::default()
    }
}

/// Setelah aplikasi dibuka lagi: lanjutkan klip yang rencananya sudah ada, tutup putaran yang terputus sebelum itu.
pub async fn recover(ctx: &Ctx) -> Result<Vec<i64>> {
    let (clips, runs) = {
        let db = db!(ctx);
        let mut c = db.clips_with_status(ClipStatus::Planned)?;
        c.extend(db.clips_with_status(ClipStatus::Rendering)?);
        (c, db.unfinished_runs()?)
    };
    let resumable: HashSet<i64> = clips.iter().filter_map(|c| c.run_id).collect();
    for (id, _) in runs.iter().filter(|(id, _)| !resumable.contains(id)) {
        db!(ctx).set_run_status(*id, RunStatus::Interrupted, "Aplikasi ditutup sebelum kandidat terpilih")?;
    }
    let mut done = vec![];
    for c in clips {
        if !matches!(c.kind.as_str(), "auto" | "manual" | URL_KIND | crate::long::KIND) {
            db!(ctx).set_clip_status(c.id, ClipStatus::Failed, "Terputus saat aplikasi ditutup. Buat atau ekspor lagi.")?;
            continue;
        }
        db!(ctx).set_clip_status(c.id, ClipStatus::Rendering, "Dilanjutkan setelah aplikasi dibuka lagi")?;
        match produce(ctx, c.id).await {
            Ok(()) => done.push(c.id),
            Err(e) => {
                unfinished(ctx, c.id, c.run_id, &e)?;
            }
        }
    }
    Ok(done)
}

/// Tutup pekerjaan yang dihentikan pengguna; `only` = hanya milik automation ini.
pub fn mark_stopped(db: &SharedDb, only: Option<&str>) -> Result<()> {
    let db = db.lock().unwrap();
    for st in [ClipStatus::Planned, ClipStatus::Rendering] {
        for c in db.clips_with_status(st)? {
            if only.is_some_and(|a| db.clip_automation(c.id).is_ok_and(|x| x != a)) {
                continue;
            }
            db.set_clip_status(c.id, ClipStatus::Failed, "Dihentikan pengguna")?;
            db.flow(&crate::db::cycle(c.run_id, c.id), "selesai", "salah", "Dihentikan pengguna")?;
        }
    }
    for (id, _) in db.unfinished_runs()? {
        if only.is_some_and(|a| db.run_automation(id).is_ok_and(|x| x != a)) {
            continue;
        }
        db.set_run_status(id, RunStatus::Interrupted, "Dihentikan pengguna")?;
        db.flow(&format!("r{id}"), "selesai", "salah", "Dihentikan pengguna")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_plan_contains_anchor() {
        let lim = Limits { min: 30.0, max: 100.0, target: 60.0, words: vec![] };
        for at in [0.0, 5.0, 100.0, 299.0] {
            let p = plan_without_transcript(at, 300.0, &lim);
            let (a, b) = p.span().unwrap();
            assert!(a <= at && at <= b && a >= 0.0 && b <= 300.0 + 1e-6 && (b - a - 60.0).abs() < 1e-6);
        }
    }
}
