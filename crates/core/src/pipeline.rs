//! Satu putaran: pindai → pilih → susun timeline → render → periksa → antrekan (bila diaktifkan).
//! Tiap putaran menghasilkan paling banyak satu klip. Semua langkah tersimpan sehingga bisa dilanjutkan.

use crate::config::{ChannelConfig, ChannelRule, Settings};
use crate::discovery::Discovery;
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

/// Sumber yang gagal dicoba tidak diulang selama ini.
const REJECT_COOLDOWN_H: i64 = 6;
/// Batas verifikasi entri terbaru per kanal per putaran.
const MAX_NEWEST_CHECKS: usize = 6;

pub struct Ctx {
    pub db: SharedDb,
    pub settings: Settings,
    pub discovery: Discovery,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Clip(i64),
    Exhausted,
}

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
    let run = db!(ctx).create_run(kind)?;
    match auto(ctx, run).await {
        Ok(o) => Ok(o),
        Err(e) => {
            db!(ctx).set_run_status(run, RunStatus::Failed, &format!("{e:#}"))?;
            Err(e)
        }
    }
}

async fn scan(ctx: &Ctx, run: i64) -> Result<()> {
    let s = &ctx.settings;
    let chans: Vec<&ChannelConfig> = s.channels.iter().filter(|c| c.enabled).collect();
    if chans.is_empty() {
        bail!("belum ada kanal yang aktif");
    }
    let mut failed = vec![];
    for ch in &chans {
        db!(ctx).run_event(run, RunStatus::Scanning, &format!("Memindai {}", ch.name))?;
        match ctx.discovery.list_lives(ch, s.entries_per_channel).await {
            Ok(list) => {
                let db = db!(ctx);
                for e in &list {
                    db.upsert_source(e)?;
                }
                db.mark_channel_scan(&ch.id, None)?;
            }
            Err(e) => {
                let m = format!("{e:#}");
                let db = db!(ctx);
                db.mark_channel_scan(&ch.id, Some(&m))?;
                db.run_event(run, RunStatus::Scanning, &format!("{} gagal dipindai: {m}", ch.name))?;
                failed.push(m);
                continue;
            }
        }
        verify_channel(ctx, run, ch).await?;
    }
    if failed.len() == chans.len() {
        bail!("semua kanal gagal dipindai: {}", failed[0]);
    }
    Ok(())
}

async fn verify(ctx: &Ctx, run: i64, e: &SourceEntry) -> Result<Option<SourceEntry>> {
    match ctx.discovery.verify(e).await {
        Ok(v) => {
            db!(ctx).upsert_source(&v)?;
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

async fn auto(ctx: &Ctx, run: i64) -> Result<Outcome> {
    let s = &ctx.settings;
    scan(ctx, run).await?;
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
        }
    }
    let mut tries = 0;
    for (rank, c) in list.iter().enumerate() {
        if tries >= s.max_attempts_per_run {
            let db = db!(ctx);
            for (i, x) in list[rank..].iter().take(10).enumerate() {
                db.add_candidate(run, &x.entry, x.pool, rank + i, "not_tried", "Batas percobaan putaran ini tercapai")?;
            }
            break;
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
                    let db = db!(ctx);
                    db.set_clip_status(clip, ClipStatus::Failed, &format!("{e:#}"))?;
                    db.add_candidate(run, &c.entry, c.pool, rank, "rejected", &format!("Render gagal: {e:#}"))?;
                    return Err(e.context("render klip"));
                }
                return Ok(Outcome::Clip(clip));
            }
            Err(e) => db!(ctx).add_candidate(run, &c.entry, c.pool, rank, "rejected", &format!("{e:#}"))?,
        }
    }
    let why = if list.is_empty() && no_media > 0 {
        format!("{no_media} kandidat tidak punya media yang diizinkan. Taruh berkas video di pustaka media, atau nyalakan izin ambil media untuk kanalnya.")
    } else {
        format!("{tries} kandidat dicoba, belum ada momen yang lolos; {cooling} sedang jeda")
    };
    db!(ctx).set_run_status(run, RunStatus::Exhausted, &why)?;
    Ok(Outcome::Exhausted)
}

/// Periksa satu kandidat sampai punya rencana cerita yang lolos validasi.
async fn prepare(ctx: &Ctx, run: i64, c: &Candidate) -> Result<i64> {
    let s = &ctx.settings;
    let ch = s.channel(&c.entry.channel_id).context("kanal tidak dikenal")?;
    db!(ctx).set_run_status(run, RunStatus::Planning, &format!("Memeriksa: {}", c.entry.title))?;
    let entry = if c.entry.verified {
        c.entry.clone()
    } else {
        let v = verify(ctx, run, &c.entry).await?.context("metadata tidak bisa diverifikasi")?;
        if !v.is_finished_live() {
            bail!("bukan live yang sudah selesai");
        }
        let usage = db!(ctx).usage_records()?;
        if let Some(r) = crate::selection::duplicate_reason(&v, &usage, s.duplicate_title_window_hours) {
            bail!(r);
        }
        v
    };
    let access = MediaAccess::new(s);
    let source = access.media_for(&entry.id, ch).context("media tidak tersedia")?;
    let transcript = match (access.transcript(&entry.id).await, &source) {
        (Ok(t), _) => t,
        // Video sendiri tanpa subtitle: ucapannya ditulis di komputer ini.
        (Err(_), MediaSource::Local(p)) => listen(s, p, 0.0, f64::INFINITY).await.context("video ini belum punya transkrip")?,
        (Err(e), _) => return Err(e),
    };
    let media_duration = match &source {
        MediaSource::Local(p) => Some(render::probe(s, p).await?.duration),
        MediaSource::Remote { .. } => entry.duration_s,
    };
    let (plan, note) = timeline::plan(s, &s.work_dir.join("rencana"), &transcript, &PlanRequest {
        source_id: &entry.id, title: &entry.title, channel: &ch.name, rule: &ch.rule, anchor: None, media_duration,
    })
    .await?;
    let path = match &source {
        MediaSource::Local(p) => Some(p.to_string_lossy().into_owned()),
        _ => None,
    };
    let id = {
        let db = db!(ctx);
        db.run_event(run, RunStatus::Planning, &format!("Timeline disusun: {note}"))?;
        db.create_clip(Some(run), "auto", Some(&entry.id), Some(&ch.id), path.as_deref(), &serde_json::to_string(&plan)?)?
    };
    save_transcript(s, id, &transcript)?;
    Ok(id)
}

fn save_transcript(s: &Settings, clip: i64, t: &Transcript) -> Result<()> {
    let d = clip_dir(s, clip);
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join("transkrip.json"), serde_json::to_vec(t)?)?;
    Ok(())
}

/// Render klip yang rencananya sudah tersimpan. Dipakai untuk putaran baru, klip manual, dan pemulihan.
pub async fn produce(ctx: &Ctx, clip: i64) -> Result<()> {
    let s = &ctx.settings;
    let row = db!(ctx).clip(clip)?.context("klip tidak ditemukan")?;
    let manual = row.kind == "manual";
    let plan: Plan = serde_json::from_str(row.plan_json.as_deref().context("rencana klip hilang")?)?;
    let dir = clip_dir(s, clip);
    let transcript: Transcript = match std::fs::read(dir.join("transkrip.json")) {
        Ok(b) => serde_json::from_slice(&b)?,
        Err(_) => Transcript::default(),
    };
    let (source, ch) = {
        let db = db!(ctx);
        let e = row.source_id.as_deref().map(|i| db.source(i)).transpose()?.flatten();
        (e, row.channel_id.as_deref().and_then(|c| s.channel(c)).cloned())
    };
    let note = |st: ClipStatus, m: &str| db!(ctx).set_clip_status(clip, st, m);
    note(ClipStatus::Rendering, "Menyiapkan media")?;

    let (a, b) = plan.span().context("rencana kosong")?;
    let from = (a - 1.0).max(0.0);
    let video = dir.join("sumber.mp4");
    match &row.source_path {
        Some(p) => render::normalize_span(s, Path::new(p), from, b + 1.0, &video).await?,
        None => {
            let (e, ch) = (source.as_ref().context("sumber hilang")?, ch.as_ref().context("kanal hilang")?);
            let raw = dir.join("unduhan.mp4");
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

    let hook_voice = match voice::synthesize_hook(s, &plan.hook, &dir).await {
        Ok(v) => v,
        Err(e) => {
            note(ClipStatus::Rendering, &format!("Hook memakai teks saja: {e:#}"))?;
            None
        }
    };

    let title = source.as_ref().map(|e| e.title.as_str()).unwrap_or("");
    let name = ch.as_ref().map(|c| c.name.as_str()).unwrap_or("Klip");
    let mut copy = copywriting::build(&plan, title, name, row.source_id.as_deref(), ch.as_ref().map(|c| &c.hashtags[..]).unwrap_or(&[]));
    let research = if s.seo_research_enabled && !manual && matches!(ctx.discovery, Discovery::YtDlp { .. }) {
        research(ctx, &seo::query_for(title, name)).await
    } else {
        None
    };
    if let Some(r) = &research {
        let text = transcript.text_between(a, b);
        let written = plan.title.is_some().then(|| copy.title.clone());
        seo::optimize(&mut copy, r, &format!("{title} {name} {} {text}", ch.as_ref().map(|c| c.hashtags.join(" ")).unwrap_or_default()));
        // Judul dari AI atau pengguna tidak ditempeli kata kunci.
        if let Some(t) = written {
            copy.title = t;
        }
    }

    note(ClipStatus::Rendering, "Merender")?;
    let mut local = plan.shifted(from);
    let words = transcript.shifted(from).words;
    // Tanpa transkrip tidak diketahui mana yang penting, jadi klip dibiarkan utuh.
    if !words.is_empty() {
        let quiet = crate::fx::silences(s, &video.to_string_lossy(), 0.0, b + 1.0 - from, 0.8).await.unwrap_or_default();
        timeline::tighten(&mut local, &words, &quiet, s.min_content_seconds);
        // Beri napas setelah kata terakhir, selama belum masuk kalimat berikutnya.
        if let Some(l) = local.segments.last_mut() {
            let next = words.iter().map(|w| w.start).find(|w| *w >= l.end - 0.05).unwrap_or(f64::INFINITY);
            l.end = (l.end + 0.6).min(next.max(l.end));
        }
    }
    let path = |p: &str| Some(PathBuf::from(p)).filter(|p| !p.as_os_str().is_empty() && p.exists());
    let job = render::RenderJob {
        video,
        plan: local,
        words,
        facecam: ch.as_ref().map(|c| c.facecam.clone()).unwrap_or_default(),
        hook_voice,
        watermark_text: s.watermark_text.clone(),
        watermark_image: path(&s.watermark_path),
        outro_text: s.outro_text.clone(),
        outro_video: path(&s.outro_path),
        output: output_path(s, &copy.title, clip),
        work: dir,
    };
    let (info, engine, doc) = render::render(s, &job).await?;
    let report = seo::score(&copy.title, &plan.hook, &copy.description, &copy.hashtags, info.duration, research.as_ref());

    let db = db!(ctx);
    db.set_clip_output(clip, &job.output.to_string_lossy(), info.duration, &copy.title, &copy.description, &copy.hashtags.join(" "))?;
    db.set_clip_doc(clip, &doc)?;
    db.set_clip_seo(clip, &report)?;
    if manual {
        db.set_clip_status(clip, ClipStatus::Exported, &format!("Diekspor lokal ({engine}, {:.0} dtk)", info.duration))?;
        return Ok(());
    }
    if let Some(e) = &source {
        db.record_usage(e, "openklip")?;
        db.mark_channel_turn(&e.channel_id)?;
    }
    db.set_clip_status(clip, ClipStatus::Ready, &format!("Lolos pemeriksaan ({engine}, {:.0} dtk)", info.duration))?;
    let queued = if s.publishing_enabled { publish::enqueue(&db, s, clip)? } else { vec![] };
    if !queued.is_empty() {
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
                source_id: &stem, title: &stem, channel: "", rule: &ChannelRule::General, anchor: Some(r.at), media_duration: Some(duration),
            };
            (timeline::plan(s, &s.work_dir.join("rencana"), &t, &req).await?.0, t)
        }
        None => match listen(s, &r.path, r.at - lim.max, r.at + lim.max).await {
            Ok(t) if !t.words.is_empty() => {
                let req = PlanRequest {
                    source_id: &stem, title: &stem, channel: "", rule: &ChannelRule::General, anchor: Some(r.at), media_duration: Some(duration),
                };
                match timeline::plan(s, &s.work_dir.join("rencana"), &t, &req).await {
                    Ok((p, _)) => (p, t),
                    Err(_) => (plan_without_transcript(r.at, duration, &lim), t),
                }
            }
            _ => (plan_without_transcript(r.at, duration, &lim), Transcript::default()),
        },
    };
    if !r.hook.trim().is_empty() {
        plan.hook = r.hook.trim().into();
    }
    plan.title = Some(if r.title.trim().is_empty() { stem } else { r.title.trim().into() });
    let id = db!(ctx).create_clip(None, "manual", None, None, Some(&r.path.to_string_lossy()), &serde_json::to_string(&plan)?)?;
    save_transcript(s, id, &transcript)?;
    if let Err(e) = produce(ctx, id).await {
        db!(ctx).set_clip_status(id, ClipStatus::Failed, &format!("{e:#}"))?;
        return Err(e);
    }
    Ok(id)
}

/// Tulis ucapan `[from,to]` dengan Whisper lokal. Hasilnya disimpan supaya video yang sama tidak diproses dua kali.
async fn listen(s: &Settings, video: &Path, from: f64, to: f64) -> Result<Transcript> {
    let total = render::probe(s, video).await?.duration;
    let (a, b) = (from.max(0.0), to.min(total));
    let stem = video.file_stem().and_then(|x| x.to_str()).unwrap_or("video");
    let cache = s.work_dir.join("subs").join(format!("{stem}-{a:.0}-{b:.0}.whisper.json"));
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
        if !matches!(c.kind.as_str(), "auto" | "manual") {
            db!(ctx).set_clip_status(c.id, ClipStatus::Failed, "Terputus saat aplikasi ditutup. Buat atau ekspor lagi.")?;
            continue;
        }
        db!(ctx).set_clip_status(c.id, ClipStatus::Rendering, "Dilanjutkan setelah aplikasi dibuka lagi")?;
        match produce(ctx, c.id).await {
            Ok(()) => done.push(c.id),
            Err(e) => {
                let db = db!(ctx);
                let m = format!("{e:#}");
                db.set_clip_status(c.id, ClipStatus::Failed, &m)?;
                if let Some(r) = c.run_id {
                    db.set_run_status(r, RunStatus::Failed, &m)?;
                }
            }
        }
    }
    Ok(done)
}

/// Tutup pekerjaan yang dihentikan pengguna.
pub fn mark_stopped(db: &SharedDb) -> Result<()> {
    let db = db.lock().unwrap();
    for st in [ClipStatus::Planned, ClipStatus::Rendering] {
        for c in db.clips_with_status(st)? {
            db.set_clip_status(c.id, ClipStatus::Failed, "Dihentikan pengguna")?;
        }
    }
    for (id, _) in db.unfinished_runs()? {
        db.set_run_status(id, RunStatus::Interrupted, "Dihentikan pengguna")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_plan_contains_anchor() {
        let lim = Limits { min: 30.0, max: 100.0, target: 60.0 };
        for at in [0.0, 5.0, 100.0, 299.0] {
            let p = plan_without_transcript(at, 300.0, &lim);
            let (a, b) = p.span().unwrap();
            assert!(a <= at && at <= b && a >= 0.0 && b <= 300.0 + 1e-6 && (b - a - 60.0).abs() < 1e-6);
        }
    }
}
