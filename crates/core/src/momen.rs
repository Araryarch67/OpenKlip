//! Banyak momen dari satu video: dicari dulu, dipilih pengguna, baru dijadikan klip.

use crate::brief::Brief;
use crate::media::Transcript;
use crate::model::*;
use crate::pipeline::{self, Ctx, URL_KIND, clock};
use crate::timeline::{self, Found, Limits, Plan, PlanRequest};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const KEY: &str = "moments";
pub const MAX: usize = 15;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
    id: usize,
    /// Ucapan pertama, supaya momennya dikenali walau belum berjudul.
    quote: String,
    #[serde(flatten)]
    found: Found,
    clip: Option<i64>,
}

/// Hasil pencarian terakhir.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Search {
    source: String,
    title: String,
    channel: String,
    brief: Option<Brief>,
    at: chrono::DateTime<chrono::Utc>,
    items: Vec<Item>,
}

fn load(db: &crate::db::Db) -> Option<Search> {
    db.get_state(KEY).ok().flatten().and_then(|x| serde_json::from_str(&x).ok())
}

/// Klip yang benar-benar jadi atau masih dikerjakan; yang gagal atau dihapus boleh dibuat lagi.
fn alive(db: &crate::db::Db, clip: Option<i64>) -> Option<i64> {
    clip.filter(|id| db.conn.query_row("SELECT 1 FROM clips WHERE id=?1 AND gone=0 AND status<>'failed'", [id], |_| Ok(())).is_ok())
}

pub fn view(db: &crate::db::Db) -> Value {
    let Some(s) = load(db) else { return Value::Null };
    let items: Vec<Value> = s.items.iter().map(|m| {
        let (a, b) = m.found.plan.span().unwrap_or_default();
        json!({"id":m.id,"start":a,"end":b,"from":clock(a),"seconds":m.found.plan.content_seconds().round(),"score":m.found.score,"why":m.found.why,
            "title":m.found.plan.title,"hook":m.found.plan.hook,"quote":m.quote,"clip":alive(db, m.clip)})
    }).collect();
    json!({"source":s.source,"title":s.title,"channel":s.channel,"brief":s.brief.map(|b| b.name),"at":s.at,"items":items})
}

pub fn clear(db: &crate::db::Db) -> Result<()> {
    db.set_state(KEY, "null")
}

/// Bagian video yang sudah menjadi klip, supaya tidak ditawarkan lagi.
fn used(db: &crate::db::Db, source: &str) -> Result<Vec<(f64, f64)>> {
    let mut q = db.conn.prepare("SELECT plan_json FROM clips WHERE source_id=?1 AND status<>'failed' AND plan_json IS NOT NULL")?;
    let l: Vec<String> = q.query_map([source], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(l.iter().filter_map(|p| serde_json::from_str::<Plan>(p).ok()?.span()).collect())
}

fn transcript_file(ctx: &Ctx, source: &str) -> std::path::PathBuf {
    ctx.settings.work_dir.join("rencana").join(format!("{source}.momen.json"))
}

/// Cari sampai `count` momen di satu video. Belum ada yang dirender.
pub async fn find(ctx: &Ctx, id: &str, count: usize) -> Result<usize> {
    let run = ctx.db.lock().unwrap().create_run(URL_KIND)?;
    let cy = format!("r{run}");
    ctx.say(&cy, "mulai", "ok", "Mencari beberapa momen dari alamat video yang kamu tempel");
    let r = search(ctx, &cy, id, count.clamp(1, MAX)).await;
    match &r {
        Ok(n) => {
            ctx.say(&cy, "selesai", "ok", format!("{n} momen ditemukan. Pilih yang mau dijadikan klip."));
            ctx.db.lock().unwrap().set_run_status(run, RunStatus::ClipReady, &format!("{n} momen siap dipilih"))?;
        }
        Err(e) => {
            ctx.say(&cy, "selesai", "salah", format!("Berhenti: {e:#}"));
            ctx.db.lock().unwrap().set_run_status(run, RunStatus::Failed, &format!("{e:#}"))?;
        }
    }
    r
}

async fn search(ctx: &Ctx, cy: &str, id: &str, count: usize) -> Result<usize> {
    let s = &ctx.settings;
    let v = pipeline::watch(ctx, cy, id, None).await?;
    let done = used(&ctx.db.lock().unwrap(), id)?;
    ctx.say(cy, "momen", "info", format!("Mencari sampai {count} momen yang masing-masing utuh"));
    let found = timeline::plans(s, &s.work_dir.join("rencana"), &v.transcript, &PlanRequest {
        source_id: id, title: &v.entry.title, channel: &v.name, topic: v.entry.channel_id.starts_with(crate::config::TOPIC), rule: &v.rule, anchor: None, media_duration: v.duration, hint: Some(&v.hint),
    }, count, &done).await?;
    let f = transcript_file(ctx, id);
    std::fs::create_dir_all(f.parent().context("folder kerja")?)?;
    std::fs::write(f, serde_json::to_vec(&v.transcript)?)?;
    let items: Vec<Item> = found.into_iter().enumerate().map(|(i, found)| {
        let a = found.plan.span().unwrap_or_default().0;
        Item { id: i + 1, quote: v.transcript.text_between(a, a + 8.0).chars().take(140).collect(), found, clip: None }
    }).collect();
    let n = items.len();
    let db = ctx.db.lock().unwrap();
    for m in &items {
        db.flow(cy, "momen", "info", &format!("{} {}", clock(m.found.plan.span().unwrap_or_default().0), m.found.plan.title.as_deref().unwrap_or(&m.quote)))?;
    }
    db.set_state(KEY, &serde_json::to_string(&Search { source: id.into(), title: v.entry.title.clone(), channel: v.name, brief: s.brief.clone(), at: chrono::Utc::now(), items })?)?;
    Ok(n)
}

/// Periksa pilihan sebelum pekerjaan dimulai. Kosong = semua yang belum jadi klip.
pub fn pick(db: &crate::db::Db, s: &crate::config::Settings, ids: &[usize]) -> Result<Vec<usize>> {
    let l = load(db).context("cari momennya dulu")?;
    if let Some(x) = ids.iter().find(|x| !l.items.iter().any(|m| m.id == **x)) {
        bail!("momen {x} tidak ada di daftar");
    }
    let l: Vec<usize> = l.items.iter().filter(|m| (ids.is_empty() || ids.contains(&m.id)) && alive(db, m.clip).is_none()).map(|m| m.id).collect();
    ensure!(!l.is_empty(), "momen yang dipilih sudah jadi klip semua");
    ensure!(s.keep_clips == 0 || l.len() <= s.keep_clips as usize, "OpenKlip diatur menyimpan paling banyak {} klip, jadi sebagian klip ini akan langsung terhapus. Pilih lebih sedikit, atau naikkan batasnya di halaman Klip", s.keep_clips);
    Ok(l)
}

/// Buat klip dari momen yang dipilih, satu per satu. Mengembalikan jumlah yang jadi dan yang belum.
pub async fn make(ctx: &Ctx, ids: &[usize]) -> Result<(usize, usize)> {
    let made = {
        let db = ctx.db.lock().unwrap();
        let mut l = load(&db).context("cari momennya dulu")?;
        let t: Transcript = serde_json::from_slice(&std::fs::read(transcript_file(ctx, &l.source)).context("ucapan videonya sudah tidak ada. Cari momennya lagi")?)?;
        let e = db.source(&l.source)?.context("data videonya sudah tidak ada. Cari momennya lagi")?;
        let local = crate::media::find_by_stem(&ctx.settings.media_library_dir, &l.source, crate::media::VIDEO_EXT);
        let mut made = vec![];
        // Semua dicatat dulu, supaya yang belum sempat dibuat dilanjutkan setelah aplikasi dibuka lagi.
        for m in l.items.iter_mut().filter(|m| ids.contains(&m.id)) {
            let run = db.create_run(URL_KIND)?;
            let plan = Plan { brief: l.brief.clone(), ..m.found.plan.clone() };
            let clip = db.create_clip(Some(run), URL_KIND, Some(&e.id), Some(&e.channel_id), local.as_deref().map(|p| p.to_string_lossy()).as_deref(), &serde_json::to_string(&plan)?)?;
            pipeline::save_transcript(&ctx.settings, clip, &t)?;
            db.set_run_selection(run, &e.id, "Momen dipilih pengguna", 1)?;
            db.set_run_status(run, RunStatus::Rendering, &format!("Merender klip dari: {}", e.title))?;
            m.clip = Some(clip);
            made.push((clip, run));
        }
        db.set_state(KEY, &serde_json::to_string(&l)?)?;
        made
    };
    let (mut ok, all) = (0, made.len());
    for (i, (clip, run)) in made.into_iter().enumerate() {
        ctx.say(&format!("r{run}"), "mulai", "ok", format!("Klip {} dari {all}", i + 1));
        match pipeline::produce(ctx, clip).await {
            Ok(()) => {
                ok += 1;
                ctx.say(&format!("r{run}"), "selesai", "ok", format!("Klip {clip} siap."));
            }
            // Satu yang gagal tidak menghentikan yang lain.
            Err(e) => {
                ctx.say(&format!("r{run}"), "selesai", "salah", format!("Klip {clip} belum jadi: {e:#}"));
                pipeline::unfinished(ctx, clip, Some(run), &e)?;
            }
        }
    }
    Ok((ok, all - ok))
}

/// Jumlah momen terbanyak yang masuk akal untuk video sepanjang ini.
pub fn room(seconds: Option<f64>, lim: &Limits) -> usize {
    seconds.map_or(MAX, |d| ((d / lim.min) as usize).clamp(1, MAX))
}
