//! Penyuntingan gaya EtaKlip → MP4 1080×1920, 30 fps, H.264/AAC.
//! Mesin bawaan memakai FFmpeg. FilmCraft (lewat MCP) opsional untuk klip tanpa lapisan tambahan.

use crate::config::Settings;
use crate::editor::{AudioItem, Doc, Look, TextItem, TextStyle, VideoItem, snap, Overlay};
use crate::mcp::McpClient;
use crate::media::Word;
use crate::{fx, proc};
use crate::timeline::Plan;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const WIDTH: u32 = 1080;
pub const HEIGHT: u32 = 1920;
pub const FPS: u32 = 30;
const OUTRO_SECONDS: f64 = 2.0;
/// Efek suara penutup dipotong di sini supaya klip tidak molor.
const MAX_SFX: f64 = 4.0;
/// Bagian layar untuk kamera wajah pada susunan bertumpuk.
pub const CAM_PART: f64 = 0.34;
/// Pita blur di atas kamera wajah, tempat judul.
pub const BAND: f64 = 0.12;
/// Bagian lebar untuk wajah dan celahnya pada kanvas mendatar.
pub const SIDE_PART: f64 = 0.34;
const SIDE_GAP: u32 = 8;
/// Potongan video per perintah FFmpeg; dokumen yang lebih panjang disatukan bertahap.
const BATCH: usize = 16;
pub const COMIC: &str = "Bangers";
/// Jarak baris judul berwarna, kali ukuran teks. Sama dengan TeksKlip.qml.
const LINE: f64 = 0.95;
const BASE_ZOOM: f64 = 1.2;
const TEXT_MARGIN: f64 = 70.0;
/// Tick FilmCraft per detik.
const TICKS: f64 = 254_016_000_000.0;

fn ticks(s: f64) -> i64 {
    // Kunci ke batas frame supaya potongan tidak meninggalkan celah satu frame.
    ((s * FPS as f64).round() / FPS as f64 * TICKS) as i64
}

/// Pekerjaan render. Timestamp `plan` dan `words` relatif terhadap `video`.
#[derive(Debug, Clone, Serialize)]
pub struct RenderJob {
    pub video: PathBuf,
    pub plan: Plan,
    pub words: Vec<Word>,
    /// Letak kamera wajah; bila ada, wajah ditaruh di atas dan gameplay di bawah.
    #[serde(default)]
    pub cam: Option<[f64; 4]>,
    /// Efek suara penutup dan panjangnya.
    #[serde(default)]
    pub end_sfx: Option<(PathBuf, f64)>,
    pub hook_voice: Option<PathBuf>,
    pub watermark_text: String,
    pub watermark_image: Option<PathBuf>,
    /// Pembeda antar klip untuk pilihan acak.
    #[serde(default)]
    pub seed: u64,
    pub outro_video: Option<PathBuf>,
    pub output: PathBuf,
    pub work: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaInfo {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub video_codec: String,
    pub audio_codec: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Subtitle {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub emphasis: bool,
    /// Awal tiap kata, dari awal kelompok.
    pub words: Vec<f64>,
}

pub async fn probe(settings: &Settings, path: &Path) -> Result<MediaInfo> {
    let mut c = proc::cmd(&settings.ffprobe_path);
    c.args(["-v", "error", "-show_entries", "format=duration:stream=codec_type,codec_name,width,height,avg_frame_rate", "-of", "json"])
        .arg(path);
    let out = proc::run(c, Duration::from_secs(60), "ffprobe").await?;
    let v: Value = serde_json::from_slice(&out.stdout)?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let video = streams.iter().find(|s| s["codec_type"] == "video").context("berkas tidak punya video")?;
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    let fps = video["avg_frame_rate"]
        .as_str()
        .and_then(|s| s.split_once('/'))
        .and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok().filter(|b| *b > 0.0)?))
        .unwrap_or(0.0);
    Ok(MediaInfo {
        duration: v["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0),
        width: video["width"].as_u64().unwrap_or(0) as u32,
        height: video["height"].as_u64().unwrap_or(0) as u32,
        fps,
        video_codec: video["codec_name"].as_str().unwrap_or("").into(),
        audio_codec: audio.and_then(|a| a["codec_name"].as_str()).map(String::from),
    })
}

/// Potong `[start,end]` dan seragamkan ke H.264/AAC 30 fps agar penyunting tidak bergantung pada codec sumber.
pub async fn normalize_span(settings: &Settings, src: &Path, start: f64, end: f64, out: &Path) -> Result<()> {
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-ss", &format!("{start:.3}"), "-i"])
        .arg(src)
        .args(["-t", &format!("{:.3}", end - start), "-map", "0:v:0", "-map", "0:a:0?", "-vf"])
        .arg(format!("fps={FPS},scale='min(1920,iw)':-2,setsar=1,format=yuv420p"))
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "16", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"])
        .arg(out);
    proc::run(c, Duration::from_secs(1200), "FFmpeg potong sumber").await?;
    Ok(())
}

/// Subtitle kinetik: kelompok 1–3 kata pada waktu *hasil* (setelah segmen disambung).
pub fn subtitles(plan: &Plan, words: &[Word]) -> Vec<Subtitle> {
    let mut out: Vec<Subtitle> = vec![];
    let mut offset = 0.0;
    for s in &plan.segments {
        let mut group: Vec<&Word> = vec![];
        let flush = |g: &mut Vec<&Word>, out: &mut Vec<Subtitle>| {
            if let (Some(a), Some(b)) = (g.first(), g.last()) {
                out.push(Subtitle {
                    start: offset + a.start.max(s.start) - s.start,
                    end: offset + b.end.min(s.end) - s.start,
                    text: g.iter().map(|w| w.text.trim()).collect::<Vec<_>>().join(" ").to_uppercase(),
                    words: g.iter().flat_map(|w| {
                        let n = w.text.split_whitespace().count();
                        (0..n).map(|k| (w.start + (w.end - w.start) * k as f64 / n as f64 - a.start.max(s.start)).max(0.0)).collect::<Vec<_>>()
                    }).collect(),
                    emphasis: s.emphasis || g.iter().any(|w| crate::timeline::is_hype(&w.text)),
                });
            }
            g.clear();
        };
        for w in words.iter().filter(|w| {
            let mid = (w.start + w.end) / 2.0;
            let t = w.text.trim();
            mid >= s.start && mid < s.end && !t.is_empty() && !t.starts_with('[') && !t.ends_with(']') && !t.starts_with('♪')
        }) {
            let chars: usize = group.iter().map(|g| g.text.chars().count() + 1).sum::<usize>() + w.text.chars().count();
            let gap = group.last().map(|g| w.start - g.end).unwrap_or(0.0);
            if group.len() >= 3 || chars > 16 || gap > 0.5 {
                flush(&mut group, &mut out);
            }
            group.push(w);
        }
        flush(&mut group, &mut out);
        offset += s.end - s.start;
    }
    // Tahan tiap kelompok sampai kelompok berikutnya bila jedanya pendek; jangan pernah tumpang tindih.
    for i in 0..out.len() {
        let next = out.get(i + 1).map(|n| n.start).unwrap_or(offset);
        let hold = (out[i].start + 0.25).max(out[i].end);
        out[i].end = if next - out[i].end < 0.35 { next } else { hold.min(next) };
    }
    out.retain(|s| s.end - s.start > 1.0 / FPS as f64);
    out
}

pub async fn filmcraft_available(settings: &Settings) -> bool {
    let mut c = proc::cmd(&settings.filmcraft_path);
    c.arg("--version");
    proc::run(c, Duration::from_secs(10), "FilmCraft").await.is_ok()
}

/// Dua kata terpanjang di judul diberi warna.
pub(crate) fn accents(title: &str) -> Vec<usize> {
    let mut w: Vec<(usize, usize)> = title.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).count()).enumerate().filter(|w| w.1 > 3).collect();
    w.sort_by_key(|x| std::cmp::Reverse(x.1));
    let mut l: Vec<usize> = w.into_iter().take(2).map(|x| x.0).collect();
    l.sort();
    l
}

/// Susun dokumen edit dari rencana cerita: hook, isi, subtitle kinetik, watermark, outro.
pub async fn doc_from_job(settings: &Settings, job: &RenderJob) -> Result<Doc> {
    let info = probe(settings, &job.video).await?;
    let src = std::path::absolute(&job.video)?.to_string_lossy().into_owned();
    let vid = |inp: f64, dur: f64| VideoItem { inp, ..VideoItem::new(src.clone(), dur, info.duration, Look::Framed, info.audio_codec.is_some()) };
    let text = |text: &str, start: f64, dur: f64, size: f64, y: f64| TextItem::new(text, start, dur, size, y);
    let mut d = Doc::default();
    let hook = job.plan.hook.trim();
    // FilmCraft hanya bisa menggambar teks polos.
    let simple = settings.renderer == "filmcraft" && job.cam.is_none();
    let mut hook_len = 2.8;
    if let Some(v) = &job.hook_voice {
        let len = audio_duration(settings, v).await?;
        hook_len = snap(len + 0.3);
        let at = job.plan.hook_frame_at.unwrap_or(0.0).min(info.duration - hook_len).max(0.0);
        d.push_video(VideoItem { look: Look::Blur, muted: true, ..vid(at, hook_len) });
        let id = d.id();
        d.audio.push(AudioItem { id, ..AudioItem::new(std::path::absolute(v)?.to_string_lossy().into_owned(), 0.0, len) });
    }
    let content = d.video_end();
    let mut starts = vec![];
    for (i, s) in job.plan.segments.iter().enumerate() {
        starts.push(d.video_end());
        let dur = (s.end - s.start).min(info.duration - s.start);
        // Zoom bergantian menyamarkan sambungan dan menjaga gambar tetap hidup.
        let zoom = if s.emphasis { 1.75 } else if i % 2 == 0 { BASE_ZOOM } else { BASE_ZOOM + 0.25 };
        let mut v = VideoItem { zoom, push_in: s.emphasis, gain_db: if s.emphasis { 3.0 } else { 0.0 }, ..vid(s.start, dur) };
        if let Some([x, y, w, h]) = job.cam {
            v.look = Look::Stacked;
            // Reaksi: wajah lebih dekat, gameplay ikut mendekat.
            let k = if s.emphasis { 0.85 } else { 1.0 };
            v.cam = Some([x + w * (1.0 - k) / 2.0, y, w * k, h * k]);
            v.zoom = if s.emphasis { 1.25 } else if i % 2 == 0 { 1.0 } else { 1.12 };
        }
        d.push_video(v);
    }
    if !hook.is_empty() {
        if simple {
            d.push_text(text(hook, 0.0, hook_len, 92.0, 0.225));
        } else {
            // Judul menetap sepanjang klip.
            let title = hook.to_uppercase();
            let lines = crate::outro::balanced(&title, if title.chars().count() > 16 { 2 } else { 1 });
            // Selebar mungkin tanpa keluar dari pita judul.
            let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
            let size = (2850.0 / longest).clamp(56.0, if lines.len() > 1 { 118.0 } else { 150.0 }).round();
            let style = TextStyle { font: COMIC.into(), accent: accents(&title), ..Default::default() };
            let title = lines.join("\n");
            d.push_text(TextItem { style, ..text(&title, 0.0, d.video_end(), size, if job.cam.is_some() { 0.066 } else { 0.18 }) });
        }
    }
    for (i, s) in subtitles(&job.plan, &job.words).into_iter().enumerate() {
        if !simple {
            let y = if job.cam.is_some() { BAND + CAM_PART } else { 0.74 };
            let style = TextStyle {
                font: COMIC.into(), anim: "kinetik".into(), times: s.words, rotation: if i % 2 == 0 { -2.5 } else { 2.5 }, ..Default::default()
            };
            d.push_text(TextItem {
                color: if s.emphasis { "#ffd60a" } else { "#ffffff" }.into(), style,
                ..text(&s.text, snap(content + s.start), snap(content + s.end) - snap(content + s.start), if s.emphasis { 160.0 } else { 142.0 }, y)
            });
            continue;
        }
        d.push_text(TextItem {
            color: if s.emphasis { "#ffd60a" } else { "#ffffff" }.into(), pop: true,
            ..text(&s.text, content + s.start, s.end - s.start, 104.0, 0.74)
        });
    }
    if job.watermark_image.is_none() && !job.watermark_text.trim().is_empty() {
        d.push_text(TextItem { opacity: 45.0, outline: false, ..text(&job.watermark_text, 0.0, d.video_end(), 54.0, if simple { 0.13 } else { 0.8 }) });
    }
    let end = d.video_end();
    let sfx = job.end_sfx.as_ref().map(|(_, l)| l.min(MAX_SFX)).unwrap_or(0.0);
    let card = snap(OUTRO_SECONDS.max(sfx));
    if let Some(o) = &job.outro_video {
        let ext = o.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let o = &if fx::IMAGE_EXT.contains(&ext.as_str()) { fx::still_video(settings, o, card).await? } else { o.clone() };
        let i = probe(settings, o).await?;
        d.push_video(VideoItem {
            src: std::path::absolute(o)?.to_string_lossy().into_owned(), look: Look::Cover, src_dur: i.duration,
            has_audio: i.audio_codec.is_some(), ..vid(0.0, i.duration)
        });
    } else if !settings.outro_text.trim().is_empty() || !settings.outro_brand.trim().is_empty() {
        let plain = Settings { outro_style: crate::outro::PLAIN.into(), ..settings.clone() };
        let at = job.plan.segments.last().map(|s| s.start.max(s.end - card)).unwrap_or(0.0);
        let o = crate::outro::Outro { src: &job.video, info: &info, cam: job.cam, at, dur: card, seed: job.seed };
        crate::outro::push(if simple { &plain } else { settings }, &mut d, o, &job.work).await?;
    }
    if let Some((p, len)) = &job.end_sfx {
        // Tanpa penutup, efeknya jatuh di detik-detik terakhir klip.
        let at = end.min(d.video_end() - sfx).max(0.0);
        let id = d.id();
        d.audio.push(AudioItem { id, src_dur: *len, gain_db: -2.0, ..AudioItem::new(p.to_string_lossy().into_owned(), snap(at), sfx) });
    }
    Ok(d)
}

/// Render klip otomatis/manual. Dokumen edit dikembalikan agar bisa dibuka di editor.
pub async fn render(settings: &Settings, job: &RenderJob) -> Result<(MediaInfo, String, Doc)> {
    std::fs::create_dir_all(&job.work)?;
    let doc = doc_from_job(settings, job).await?;
    if settings.etaklip_renderer_command.trim().is_empty() {
        let (i, e) = render_doc(settings, &doc, job.watermark_image.as_deref(), &job.output, &job.work).await?;
        return Ok((i, e, doc));
    }
    prepare_output(&job.output)?;
    let jf = job.work.join("render_job.json");
    std::fs::write(&jf, serde_json::to_vec_pretty(job)?)?;
    let c = proc::template_command(&settings.etaklip_renderer_command, &[
        ("job", &jf.to_string_lossy()),
        ("output", &job.output.to_string_lossy()),
    ])?;
    proc::run(c, Duration::from_secs(3600), "renderer EtaKlip").await?;
    Ok((validate_output(settings, &job.output, None, true, (WIDTH, HEIGHT)).await?, "EtaKlip".into(), doc))
}

fn prepare_output(output: &Path) -> Result<()> {
    if let Some(d) = output.parent() {
        std::fs::create_dir_all(d)?;
    }
    let _ = std::fs::remove_file(output);
    Ok(())
}

pub async fn render_doc(settings: &Settings, doc: &Doc, watermark: Option<&Path>, output: &Path, work: &Path) -> Result<(MediaInfo, String)> {
    if doc.video.is_empty() {
        bail!("timeline belum punya video");
    }
    std::fs::create_dir_all(work)?;
    prepare_output(output)?;
    let doc = &doc.effective();
    let audible = !doc.audio.is_empty() || doc.video.iter().any(|v| v.has_audio && !v.muted) || doc.overlay.iter().any(|o| o.has_audio && !o.muted);
    let doc = &condense(settings, fx::flatten(settings, doc).await?, work).await?;
    let engine = if settings.renderer != "filmcraft" || doc.needs_ffmpeg() || !filmcraft_available(settings).await {
        render_ffmpeg(settings, doc, watermark, output, work).await?;
        "mesin bawaan"
    } else {
        render_filmcraft(settings, doc, watermark, output).await?;
        "FilmCraft"
    };
    Ok((validate_output(settings, output, Some(doc.duration()), audible, (doc.w, doc.h)).await?, engine.into()))
}

pub async fn audio_duration(settings: &Settings, path: &Path) -> Result<f64> {
    let mut c = proc::cmd(&settings.ffprobe_path);
    c.args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(path);
    let out = proc::run(c, Duration::from_secs(30), "ffprobe suara hook").await?;
    String::from_utf8_lossy(&out.stdout).trim().parse().context("durasi suara hook tidak terbaca")
}

/// Periksa durasi, video, dan audio sebelum klip boleh masuk antrean.
pub async fn validate_output(settings: &Settings, path: &Path, seconds: Option<f64>, audible: bool, size: (u32, u32)) -> Result<MediaInfo> {
    if !path.exists() {
        bail!("renderer tidak menghasilkan berkas");
    }
    let i = probe(settings, path).await?;
    let mut errs = vec![];
    if (i.width, i.height) != size {
        errs.push(format!("ukuran {}×{}", i.width, i.height));
    }
    if i.video_codec != "h264" {
        errs.push(format!("codec video {}", i.video_codec));
    }
    if (i.fps - FPS as f64).abs() > 0.1 {
        errs.push(format!("{:.2} fps", i.fps));
    }
    match i.audio_codec.as_deref() {
        Some("aac") => {}
        other => errs.push(format!("audio {}", other.unwrap_or("tidak ada"))),
    }
    if let Some(m) = seconds
        && (i.duration - m).abs() > 0.5
    {
        errs.push(format!("durasi {:.1}s, seharusnya sekitar {:.1}s", i.duration, m));
    }
    if errs.is_empty() && audible {
        // Berkas bisa punya trek audio yang isinya hening.
        let mut c = proc::cmd(&settings.ffmpeg_path);
        c.args(["-hide_banner", "-nostats", "-i"]).arg(path).args(["-vn", "-af", "volumedetect", "-f", "null", "-"]);
        let out = proc::run(c, Duration::from_secs(120), "FFmpeg cek audio").await?;
        let log = String::from_utf8_lossy(&out.stderr);
        let mean = log
            .lines()
            .find_map(|l| l.split_once("mean_volume:"))
            .and_then(|(_, v)| v.trim().trim_end_matches(" dB").parse::<f64>().ok());
        if mean.map(|m| m < -60.0).unwrap_or(true) {
            errs.push("audio hening".into());
        }
    }
    if !errs.is_empty() {
        bail!("hasil render tidak lolos pemeriksaan: {}", errs.join(", "));
    }
    Ok(i)
}

// ---------------- FilmCraft ----------------

struct Film {
    mcp: McpClient,
    items: HashMap<String, i64>,
}

impl Film {
    async fn run(&mut self, id: &str, params: Value) -> Result<Value> {
        self.run_for(id, params, Duration::from_secs(120)).await
    }

    async fn run_for(&mut self, id: &str, params: Value, t: Duration) -> Result<Value> {
        self.mcp
            .call_tool("command_run", json!({"id":id,"params":params}), t)
            .await
            .with_context(|| format!("perintah {id}"))
    }

    async fn import(&mut self, path: &str) -> Result<i64> {
        if let Some(i) = self.items.get(path) {
            return Ok(*i);
        }
        let r = self.run("file.import", json!({"paths":[path]})).await?;
        let i = r["items"][0].as_i64().with_context(|| format!("FilmCraft tidak bisa mengimpor {path}: {}", r["errors"]))?;
        self.items.insert(path.into(), i);
        Ok(i)
    }

    /// Tempatkan media; mengembalikan ID klip (video dulu, lalu audio).
    async fn place(&mut self, params: Value) -> Result<Vec<i64>> {
        let r = self.run("timeline.place", params).await?;
        let ids: Vec<i64> = r["clips"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
        if ids.is_empty() {
            bail!("FilmCraft tidak menempatkan klip");
        }
        Ok(ids)
    }

    async fn param(&mut self, clip: i64, effect: &str, param: &str, value: Value) -> Result<()> {
        self.run("effects.setParam", json!({"clip":clip,"effect":effect,"param":param,"value":value})).await.map(|_| ())
    }

    async fn gain(&mut self, clip: Option<&i64>, db: f64) -> Result<()> {
        if let Some(c) = clip.filter(|_| db.abs() > 0.01) {
            self.run("clip.audioGain", json!({"clips":[c],"mode":"set","db":db})).await?;
        }
        Ok(())
    }
}

/// Bagi item ke jalur sehingga tidak ada yang tumpang tindih di jalur yang sama.
fn lanes(spans: &[(f64, f64)]) -> Vec<usize> {
    let mut ends: Vec<f64> = vec![];
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by(|a, b| spans[*a].0.total_cmp(&spans[*b].0));
    let mut out = vec![0; spans.len()];
    for i in order {
        let (s, d) = spans[i];
        let l = ends.iter().position(|e| *e <= s + 1e-6).unwrap_or_else(|| {
            ends.push(0.0);
            ends.len() - 1
        });
        ends[l] = s + d;
        out[i] = l;
    }
    out
}

/// Skala (persen) agar `zoom`=1 berarti pas selebar layar, dibatasi sampai memenuhi layar.
fn scale_for(info: &MediaInfo, zoom: f64, size: (u32, u32)) -> f64 {
    let fit = (size.0 as f64 / info.width.max(1) as f64).min(size.1 as f64 / info.height.max(1) as f64);
    let cover = (size.0 as f64 / info.width.max(1) as f64).max(size.1 as f64 / info.height.max(1) as f64).max(fit);
    (fit * zoom).min(cover.max(fit * (zoom - 0.6).max(1.0))) * 100.0
}

async fn render_filmcraft(settings: &Settings, doc: &Doc, watermark: Option<&Path>, output: &Path) -> Result<()> {
    let mut f = Film { mcp: McpClient::spawn(&settings.filmcraft_path, &["mcp"], "FilmCraft").await?, items: HashMap::new() };
    let tl = lanes(&doc.text.iter().map(|t| (t.start, t.dur)).collect::<Vec<_>>());
    let al = lanes(&doc.audio.iter().map(|t| (t.start, t.dur)).collect::<Vec<_>>());
    let text_lanes = tl.iter().max().map(|m| m + 1).unwrap_or(0);
    let audio_lanes = al.iter().max().map(|m| m + 1).unwrap_or(0);
    f.run("file.newProject", json!({"name":"OpenKlip"})).await?;
    f.run("file.newSequence", json!({"name":"Klip","width":doc.w,"height":doc.h,"fps":FPS,
        "video":3 + text_lanes,"audio":1 + audio_lanes})).await?;

    for v in doc.video.iter().filter(|v| !v.src.is_empty()) {
        let info = probe(settings, Path::new(&v.src)).await?;
        let item = f.import(&v.src).await?;
        let base = json!({"item":item,"time":ticks(v.start),"sourceIn":ticks(v.inp),"duration":ticks(v.dur)});
        if v.look != Look::Cover {
            let mut p = base.clone();
            merge(&mut p, json!({"track":"V1","audio":false}));
            let c = f.place(p).await?[0];
            f.run("clip.fillFrame", json!({"clips":[c]})).await?;
            f.run("effects.apply", json!({"clips":[c],"effect":"gaussian_blur"})).await?;
            f.param(c, "gaussian_blur", "blurriness", json!(60)).await?;
            f.param(c, "gaussian_blur", "repeat_edge", json!(true)).await?;
        }
        let audio = v.has_audio && !v.muted;
        if v.look == Look::Blur {
            if audio {
                let mut p = base;
                merge(&mut p, json!({"track":"A1","video":false}));
                let ids = f.place(p).await?;
                f.gain(ids.last(), v.gain_db).await?;
            }
            continue;
        }
        let mut p = base;
        merge(&mut p, json!({"track":"V2","audioTrack":"A1","audio":audio}));
        let ids = f.place(p).await?;
        if v.look == Look::Cover {
            f.run("clip.fillFrame", json!({"clips":[ids[0]]})).await?;
        } else {
            let to = scale_for(&info, v.zoom, (doc.w, doc.h));
            f.param(ids[0], "motion", "scale", json!(to)).await?;
            if v.push_in {
                for (t, s) in [(v.start, scale_for(&info, BASE_ZOOM, (doc.w, doc.h))), (v.start + 0.3, to)] {
                    f.run("effects.setParam", json!({"clip":ids[0],"effect":"motion","param":"scale","value":s,"time":ticks(t),"keyframe":true})).await?;
                }
            }
        }
        if audio {
            f.gain(ids.get(1), v.gain_db).await?;
        }
    }
    for (a, lane) in doc.audio.iter().zip(&al) {
        let item = f.import(&a.src).await?;
        let tr = format!("A{}", lane + 2);
        let ids = f
            .place(json!({"item":item,"track":tr,"video":false,"time":ticks(a.start),"sourceIn":ticks(a.inp),"duration":ticks(a.dur)}))
            .await?;
        f.gain(ids.last(), a.gain_db).await?;
    }
    for (t, lane) in doc.text.iter().zip(&tl).filter(|(t, _)| !t.text.trim().is_empty()) {
        // Tinggi blok diperkirakan supaya `y` menjadi garis tengah teks, sama seperti di pratinjau.
        let lines = wrap_lines(&t.text, t.size, doc.w);
        let top = t.y * doc.h as f64 - lines as f64 * t.size * 0.6;
        let r = f
            .run("graphics.newText", json!({"text":t.text,"track":2 + lane,"time":ticks(t.start),"seconds":t.dur,
                "position":[TEXT_MARGIN,top],"box":[doc.w as f64 - 2.0 * TEXT_MARGIN,lines as f64 * t.size * 1.35],
                "size":t.size,"font":"Inter","fontStyle":"Bold"}))
            .await?;
        let clip = r["clip"].as_i64().context("klip teks")?;
        let mut props = json!({"align":"center","fill_color":t.color,"opacity":t.opacity});
        if t.outline {
            merge(&mut props, json!({"stroke":true,"stroke_color":"#0b0d10","stroke_width":(t.size * 0.14).round()}));
        }
        f.run("graphics.set", json!({"clip":clip,"layer":0,"props":props})).await?;
        if t.pop {
            f.run("effects.setParam", json!({"clip":clip,"effect":"motion","param":"scale","value":100})).await?;
            for (at, s) in [(t.start, 80), (t.start + 0.1, 100)] {
                f.run("effects.setParam", json!({"clip":clip,"effect":"motion","param":"scale","value":s,"time":ticks(at),"keyframe":true})).await?;
            }
        }
    }
    if let Some(img) = watermark {
        let i = f.import(&img.to_string_lossy()).await?;
        let ids = f.place(json!({"item":i,"track":format!("V{}", 3 + text_lanes),"time":0,"duration":ticks(doc.video_end())})).await?;
        f.param(ids[0], "opacity", "opacity", json!(45)).await?;
    }
    // Simpan proyek supaya klip bisa dibuka lagi di FilmCraft.
    f.run("file.saveAs", json!({"path":output.with_extension("fcproj")})).await?;
    let r = f
        .run_for(
            "file.exportMedia",
            json!({"path":output,"format":"h264","audioCodec":"aac","width":doc.w,"height":doc.h,"fps":FPS,
                   "bitrateMode":"vbr1Pass","bitrateKbps":10000,"loudnessLufs":-14.0,"range":"custom",
                   "startSeconds":0.0,"endSeconds":doc.duration(),"wait":true}),
            Duration::from_secs(3600),
        )
        .await?;
    if r["offlineMedia"].as_array().map(|a| !a.is_empty()).unwrap_or(false) {
        bail!("FilmCraft kehilangan media saat ekspor: {}", r["offlineMedia"]);
    }
    Ok(())
}

fn merge(a: &mut Value, b: Value) {
    if let (Some(a), Value::Object(b)) = (a.as_object_mut(), b) {
        a.extend(b);
    }
}

fn wrap_lines(text: &str, size: f64, width: u32) -> usize {
    let per = ((width as f64 - 2.0 * TEXT_MARGIN) / (size * 0.6)).max(1.0) as usize;
    text.lines()
        .map(|l| {
            let (mut n, mut cur) = (1, 0);
            for w in l.split_whitespace() {
                let c = w.chars().count();
                if cur > 0 && cur + 1 + c > per {
                    n += 1;
                    cur = c;
                } else {
                    cur += c + (cur > 0) as usize;
                }
            }
            n
        })
        .sum::<usize>()
        .max(1)
}

// ---------------- FFmpeg (cadangan) ----------------

fn ass_time(s: f64) -> String {
    let cs = (s.max(0.0) * 100.0).round() as u64;
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, cs / 6000 % 60, cs / 100 % 60, cs % 100)
}

fn ass_escape(s: &str) -> String {
    s.replace('\\', "").replace('{', "(").replace('}', ")").replace('\n', "\\N")
}

fn bgr(c: &str) -> String {
    format!("{}{}{}", &c[5..7], &c[3..5], &c[1..3])
}

/// Hitungan waktu untuk teks penghitung.
fn clock(t: f64) -> String {
    let s = t.max(0.0).round() as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

pub fn build_ass(doc: &Doc) -> String {
    let style = |name: &str, border: u8| format!(
        "Style: {name},Inter,90,&H00FFFFFF,&H00FFFFFF,&H00100D0B,&HFF000000,-1,0,0,0,100,100,0,0,{border},0,0,5,{m},{m},0,1\n", m = TEXT_MARGIN);
    let mut s = format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {}\nPlayResY: {}\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\n[V4+ Styles]\n\
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
{}{}\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        doc.w, doc.h, style("T", 1), style("K", 3)
    );
    for (i, t) in doc.text.iter().enumerate() {
        let st = &t.style;
        let alpha = 255 - (t.opacity * 2.55).round().clamp(0.0, 255.0) as u8;
        let (x, y) = (st.x * doc.w as f64, t.y * doc.h as f64);
        let mut tags = format!("\\fs{:.0}\\1c&H{}&\\alpha&H{alpha:02X}&", t.size * 1.2, bgr(&t.color));
        if !st.boxed.is_empty() {
            tags += &format!("\\bord{:.0}\\3c&H{}&", t.size * 0.22, bgr(&st.boxed));
        } else {
            tags += &format!("\\bord{}", if t.outline { (t.size * 0.07).round() } else { 0.0 });
        }
        if !st.font.is_empty() {
            tags += &format!("\\fn{}", st.font);
        }
        if st.font == COMIC {
            // Bangers hanya punya satu ketebalan; penebalan buatan membuat hurufnya menyatu.
            tags += "\\b0";
        }
        if st.italic {
            tags += "\\i1";
        }
        if st.rotation != 0.0 {
            tags += &format!("\\frz{:.1}", -st.rotation);
        }
        let fade_in = if ["fade", "slide"].contains(&st.anim.as_str()) { 250 } else { 0 };
        let fade_out = if st.fade_out { 250 } else { 0 };
        let at = std::cell::Cell::new((x, y));
        let mut push = |a: f64, b: f64, first: bool, last: bool, body: &str| {
            let (x, y) = at.get();
            let mut g = tags.clone();
            g += &if first && st.anim == "slide" {
                format!("\\move({x:.0},{:.0},{x:.0},{y:.0},0,250)", y + t.size)
            } else {
                format!("\\pos({x:.0},{y:.0})")
            };
            if first && t.pop {
                g += "\\fscx80\\fscy80\\t(0,100,\\fscx100\\fscy100)";
            }
            let (fi, fo) = (if first { fade_in } else { 0 }, if last { fade_out } else { 0 });
            if fi + fo > 0 {
                g += &format!("\\fad({fi},{fo})");
            }
            let name = if st.boxed.is_empty() { "T" } else { "K" };
            s.push_str(&format!("Dialogue: {i},{},{},{name},,0,0,0,,{{{g}}}{body}\n", ass_time(a), ass_time(b)));
        };
        let end = t.start + t.dur;
        if !st.timer.is_empty() {
            let n = t.dur.ceil() as usize;
            for k in 0..n {
                let a = t.start + k as f64;
                let v = if st.timer == "down" { t.dur.ceil() - k as f64 } else { k as f64 };
                push(a, (a + 1.0).min(end), k == 0, k + 1 == n, &clock(v));
            }
        } else if st.anim == "kinetik" {
            // Kata muncul saat diucapkan: membal, menyala, lalu tenang. Kata berikutnya sudah punya tempat, hanya belum terlihat.
            let words: Vec<String> = t.text.split_whitespace().map(ass_escape).collect();
            let starts = t.word_starts();
            let (calm, hot) = (bgr(&t.color), if t.color.eq_ignore_ascii_case("#ffd60a") { bgr("#ff3b30") } else { bgr("#ffd60a") });
            for k in 0..words.len() {
                let a = t.start + if k == 0 { 0.0 } else { starts[k] };
                let b = if k + 1 == words.len() { end } else { t.start + starts[k + 1] };
                if b - a < 0.01 {
                    continue;
                }
                let body: Vec<String> = words.iter().enumerate().map(|(j, w)| match j.cmp(&k) {
                    std::cmp::Ordering::Less => w.clone(),
                    std::cmp::Ordering::Equal => format!(
                        "{{\\1c&H{hot}&\\fscx55\\fscy55\\t(0,90,\\fscx126\\fscy126)\\t(90,190,\\fscx106\\fscy106)}}{w}{{\\1c&H{calm}&\\fscx100\\fscy100}}"),
                    std::cmp::Ordering::Greater => format!("{{\\alpha&HFF&}}{w}"),
                }).collect();
                push(a, b, k == 0, k + 1 == words.len(), &body.join(" "));
            }
        } else if !st.accent.is_empty() {
            // Tiap baris ditulis sendiri supaya jaraknya rapat; jarak bawaan font ini terlalu longgar.
            let lines: Vec<&str> = t.text.lines().collect();
            let (mut j, half) = (0, (lines.len() as f64 - 1.0) / 2.0);
            for (n, l) in lines.iter().enumerate() {
                let body: Vec<String> = l.split_whitespace().map(|w| {
                    j += 1;
                    if st.accent.contains(&(j - 1)) { format!("{{\\1c&H{}&}}{}{{\\1c&H{}&}}", bgr("#ff1f1f"), ass_escape(w), bgr(&t.color)) } else { ass_escape(w) }
                }).collect();
                let (sin, cos) = st.rotation.to_radians().sin_cos();
                let d = (n as f64 - half) * t.size * LINE;
                at.set((x - d * sin, y + d * cos));
                push(t.start, end, true, true, &body.join(" "));
            }
        } else if st.anim == "karaoke" {
            let words: Vec<&str> = t.text.split_whitespace().collect();
            let total = words.iter().map(|w| w.chars().count()).sum::<usize>().max(1) as f64;
            let mut a = t.start;
            for k in 0..words.len() {
                let b = if k + 1 == words.len() { end } else { a + t.dur * words[k].chars().count() as f64 / total };
                let body: Vec<String> = words
                    .iter()
                    .enumerate()
                    .map(|(j, w)| if j == k { format!("{{\\1c&H0AD6FF&}}{}{{\\1c&H{}&}}", ass_escape(w), bgr(&t.color)) } else { ass_escape(w) })
                    .collect();
                push(a, b, k == 0, k + 1 == words.len(), &body.join(" "));
                a = b;
            }
        } else if st.anim == "type" {
            // Sisa teks tetap ada tetapi transparan, jadi baris tidak bergeser saat diketik.
            let ch: Vec<char> = t.text.chars().collect();
            let each = (t.dur * 0.6 / ch.len().max(1) as f64).min(0.06);
            for k in 1..=ch.len() {
                let (l, r): (String, String) = (ch[..k].iter().collect(), ch[k..].iter().collect());
                let a = t.start + (k - 1) as f64 * each;
                let b = if k == ch.len() { end } else { a + each };
                push(a, b, k == 1, k == ch.len(), &format!("{}{{\\alpha&HFF&}}{}", ass_escape(&l), ass_escape(&r)));
            }
        } else {
            push(t.start, end, true, true, &ass_escape(&t.text));
        }
    }
    s
}

/// Geser potongan gameplay menjauhi kamera wajah supaya wajahnya tidak tampil dua kali.
fn beside(cam: crate::facecam::Cam, x: f64, w: f64, full: f64) -> f64 {
    let (a, b) = (cam[0] * full, (cam[0] + cam[2]) * full);
    let x = if (a + b) / 2.0 > full / 2.0 { x.min(a - w) } else { x.max(b) };
    (x.clamp(0.0, (full - w).max(0.0)) / 2.0).round() * 2.0
}

/// Filter untuk membingkai satu klip ke kanvas; hasilnya berlabel `[out]`.
pub async fn compose_chain(settings: &Settings, v: &VideoItem, input: usize, dur: f64, size: (u32, u32), out: &str) -> Result<String> {
    let (w, h) = size;
    let bg = format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}");
    let src = format!("[{input}:v]fps={FPS},setpts=PTS-STARTPTS,tpad=stop_mode=clone:stop_duration=1,trim=0:{dur:.4}");
    Ok(match v.look {
        Look::Cover => format!("{src},{bg},setsar=1,format=yuv420p[{out}];"),
        Look::Blur => format!("{src},{bg},boxblur=30:2,setsar=1,format=yuv420p[{out}];"),
        Look::Stacked if v.cam.is_some() => {
            let info = probe(settings, Path::new(&v.src)).await?;
            let (iw, ih) = (info.width as f64, info.height as f64);
            if w > h {
                // Kanvas mendatar: gameplay di kiri, wajah di kanan.
                let side = (w as f64 * SIDE_PART / 2.0).round() as u32 * 2;
                let main = w - side - SIDE_GAP;
                let [cx, cy, cw, ch] = crate::facecam::fit(v.cam.unwrap_or_default(), iw, ih, side as f64 / h as f64);
                let z = 1.0 / v.zoom.max(1.0);
                let [gx, gy, gw, gh] = crate::facecam::fit([0.495, 0.5 - z / 2.0, 0.01, z], iw, ih, main as f64 / h as f64);
                let gx = beside(v.cam.unwrap_or_default(), gx as f64, gw as f64, iw);
                return Ok(format!("{src},split[x{out}][y{out}];[x{out}]crop={cw}:{ch}:{cx}:{cy},scale={side}:{h}:flags=lanczos,setsar=1[f{out}];\
[y{out}]crop={gw}:{gh}:{gx}:{gy},scale={main}:{h}:flags=lanczos,setsar=1,pad=iw+{SIDE_GAP}:ih:0:0:color=black[b{out}];[b{out}][f{out}]hstack,setsar=1,format=yuv420p[{out}];"));
            }
            let top = (h as f64 * CAM_PART / 2.0).round() as u32 * 2;
            let band = (h as f64 * BAND / 2.0).round() as u32 * 2;
            let low = h - top - band;
            let [cx, cy, cw, ch] = crate::facecam::fit(v.cam.unwrap_or_default(), iw, ih, w as f64 / top as f64);
            let z = 1.0 / v.zoom.max(1.0);
            // Gameplay selalu dari tengah, tempat aksinya terjadi.
            let [gx, gy, gw, gh] = crate::facecam::fit([0.495, 0.5 - z / 2.0, 0.01, z], iw, ih, w as f64 / low as f64);
            format!("{src},split=3[z{out}][x{out}][y{out}];[z{out}]{bg},boxblur=30:2,setsar=1[g{out}];[x{out}]crop={cw}:{ch}:{cx}:{cy},scale={w}:{top}:flags=lanczos,setsar=1[f{out}];\
[y{out}]crop={gw}:{gh}:{gx}:{gy},scale={w}:{low}:flags=lanczos,setsar=1[b{out}];[f{out}][b{out}]vstack[s{out}];[g{out}][s{out}]overlay=0:{band},setsar=1,format=yuv420p[{out}];")
        }
        Look::Framed | Look::Stacked => {
            let info = probe(settings, Path::new(&v.src)).await?;
            let fw = (info.width as f64 * scale_for(&info, v.zoom, size) / 200.0).round() as u32 * 2;
            format!("{src},split[x{out}][y{out}];[x{out}]{bg},boxblur=30:2[b{out}];[y{out}]scale={fw}:-2[f{out}];\
[b{out}][f{out}]overlay=(W-w)/2:(H-h)/2,setsar=1,format=yuv420p[{out}];")
        }
    })
}

/// Filter satu lapisan tambahan: skala, topeng, layar hijau, putaran, animasi, dan gerak.
fn overlay_chain(o: &Overlay, input: usize, mask: Option<usize>, size: (u32, u32), n: usize) -> (String, String) {
    let (cw, ch) = (size.0 as f64, size.1 as f64);
    let (w, h) = overlay_size(o, size);
    let mut f = format!("[{input}:v]fps={FPS},setpts=PTS-STARTPTS,");
    if o.crop.iter().any(|x| *x > 0.0) {
        let c = o.crop;
        f += &format!("crop=iw*{:.4}:ih*{:.4}:iw*{:.4}:ih*{:.4},", 1.0 - c[0] - c[2], 1.0 - c[1] - c[3], c[0], c[1]);
    }
    f += &format!("scale={w}:{h},{}{}", if o.flip_h { "hflip," } else { "" }, if o.flip_v { "vflip," } else { "" });
    if !o.key.is_empty() {
        f += &format!("chromakey=0x{}:0.16:0.08,", &o.key[1..]);
    }
    f += "format=rgba";
    if let Some(m) = mask {
        f += &format!(",split[om{n}][oa{n}];[oa{n}]alphaextract[oz{n}];[{m}:v]fps={FPS},format=gray[ok{n}];[oz{n}][ok{n}]blend=all_mode=multiply:shortest=1[oy{n}];[om{n}][oy{n}]alphamerge=shortest=1");
    }
    if !o.keys.is_empty() || o.anims.active() {
        return keyed_chain(o, f, size, n);
    }
    if o.rotation != 0.0 {
        let a = o.rotation.to_radians();
        f += &format!(",rotate={a:.5}:c=none:ow='rotw({a:.5})':oh='roth({a:.5})'");
    }
    if o.opacity < 100.0 {
        f += &format!(",colorchannelmixer=aa={:.3}", o.opacity / 100.0);
    }
    let edge = 0.35f64.min(o.dur / 3.0);
    if !o.anim.is_empty() {
        f += &format!(",fade=t=in:d={edge:.3}:alpha=1,fade=t=out:st={:.3}:d={edge:.3}:alpha=1", o.dur - edge);
    }
    let p = format!("min(max((t-{:.4})/{:.4},0),1)", o.start, o.dur);
    let (mut x, mut y) = (format!("{:.2}", o.x * cw), format!("{:.2}", o.y * ch));
    if let Some([tx, ty, tw]) = o.to {
        let k = tw / o.w;
        f += &format!(",scale=w='max(2,trunc(iw*(1+{:.5}*min(t/{:.4},1))))':h=-1:eval=frame", k - 1.0, o.dur);
        x = format!("({x}+{:.2}*{p})", (tx - o.x) * cw);
        y = format!("({y}+{:.2}*{p})", (ty - o.y) * ch);
    }
    if o.anim == "slide" {
        y = format!("({y}+{:.1}*pow(1-min(max((t-{:.4})/{edge:.3},0),1),3))", ch * 0.06, o.start);
    }
    f += &format!(",setpts=PTS+{:.4}/TB[o{n}];", o.start);
    let pos = format!("overlay=x='{x}-w/2':y='{y}-h/2':eof_action=pass:enable='between(t,{:.4},{:.4})'", o.start, o.start + o.dur - 0.5 / FPS as f64);
    (f, pos)
}

/// Lapisan dengan keyframe: kepekatan, skala, putaran, lalu letak mengikuti rumusnya.
fn keyed_chain(o: &Overlay, mut f: String, size: (u32, u32), n: usize) -> (String, String) {
    use crate::motion::opacity_chain;
    let (w, h) = overlay_size(o, size);
    let big = largest(o);
    // Tanpa keyframe, pose tetap (atau gerak lurus ke `to`) dijadikan titik supaya rumusnya satu.
    let keys = if o.keys.is_empty() {
        let k = |t: f64, pose| crate::motion::Key { t, pose, ease: String::new(), bend: [0.0; 2] };
        let a = o.pose();
        match o.to {
            Some([x, y, s]) => vec![k(0.0, a), k(o.dur, crate::motion::Pose { x, y, s, ..a })],
            None => vec![k(0.0, a)],
        }
    } else {
        o.keys.clone()
    };
    let e = |t: &str, i: usize| o.anims.expr(&keys, t, o.dur, i);
    let mut cur = format!("oq{n}");
    f += &format!("[{cur}];");
    if keys.iter().any(|k| k.pose.o < 100.0) || o.anims.touches(4) {
        f += &opacity_chain(&cur, &format!("op{n}"), &e("T", 4), o.dur, w, h);
        cur = format!("op{n}");
    }
    let s = format!("({})/{big:.5}", e("t", 2));
    f += &format!("[{cur}]scale=w='max(2,2*trunc({w}*({s})/2))':h='max(2,2*trunc({h}*({s})/2))':eval=frame");
    if keys.iter().any(|k| k.pose.r != 0.0) || o.anims.touches(3) {
        let side = 2 * (((w as f64).hypot(h as f64) * (1.0 + o.anims.reach(2)) / 2.0).ceil() as u32 + 1);
        f += &format!(",pad={side}:{side}:(ow-iw)/2:(oh-ih)/2:color=black@0:eval=frame,rotate=a='({})*PI/180':c=black@0", e("t", 3));
    }
    let edge = 0.35f64.min(o.dur / 3.0);
    if !o.anim.is_empty() {
        f += &format!(",fade=t=in:d={edge:.3}:alpha=1,fade=t=out:st={:.3}:d={edge:.3}:alpha=1", o.dur - edge);
    }
    f += &format!(",setpts=PTS+{:.4}/TB[o{n}];", o.start);
    let t = format!("(t-{:.4})", o.start);
    let pos = format!("overlay=x='({})*W-w/2':y='({})*H-h/2':eval=frame:eof_action=pass:enable='between(t,{:.4},{:.4})'",
        e(&t, 0), e(&t, 1), o.start, o.start + o.dur - 0.5 / FPS as f64);
    (f, pos)
}

/// Lebar terbesar sepanjang keyframe, supaya gambar tetap tajam saat membesar.
fn largest(o: &Overlay) -> f64 {
    o.keys.iter().map(|k| k.pose.s).reduce(f64::max).unwrap_or(o.w.max(if o.anims.active() { o.to.map_or(0.0, |t| t[2]) } else { 0.0 }))
}

fn overlay_size(o: &Overlay, size: (u32, u32)) -> (u32, u32) {
    let w = ((largest(o) * size.0 as f64 / 2.0).round() as u32 * 2).max(2);
    (w, ((w as f64 / o.shown_aspect().max(0.01) / 2.0).round() as u32 * 2).max(2))
}

/// Inter (lisensi OFL) ikut dibawa supaya teks sama di pratinjau, hasil render, dan semua komputer.
pub fn write_fonts(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, data) in [
        ("Inter-Regular.ttf", include_bytes!("../assets/Inter-Regular.ttf").as_slice()),
        ("Inter-Bold.ttf", include_bytes!("../assets/Inter-Bold.ttf").as_slice()),
        ("Bangers-Regular.ttf", include_bytes!("../assets/Bangers-Regular.ttf").as_slice()),
        ("OFL-Bangers.txt", include_bytes!("../assets/OFL-Bangers.txt").as_slice()),
        ("campur.frag.qsb", include_bytes!("../assets/campur.frag.qsb").as_slice()),
        ("OFL-Inter.txt", include_bytes!("../assets/OFL-Inter.txt").as_slice()),
    ] {
        let p = dir.join(name);
        if std::fs::metadata(&p).map(|m| m.len()).ok() != Some(data.len() as u64) {
            std::fs::write(p, data)?;
        }
    }
    Ok(())
}

/// Video dengan puluhan potongan akan membuka puluhan berkas sekaligus dan menghabiskan memori.
/// Potongannya disatukan per kelompok dulu; teks, lapisan, dan musik tetap dipasang di akhir.
async fn condense(settings: &Settings, mut doc: Doc, work: &Path) -> Result<Doc> {
    if doc.video.len() <= BATCH * 2 {
        return Ok(doc);
    }
    let mut out: Vec<VideoItem> = vec![];
    for (n, group) in doc.video.chunks(BATCH).enumerate() {
        let from = group[0].start;
        let total = group.last().map(|v| v.start + v.dur - from).unwrap_or(0.0);
        let mut c = proc::cmd(&settings.ffmpeg_path);
        c.args(["-v", "error", "-y"]);
        let (mut fc, mut cat, mut mix) = (String::new(), String::new(), String::from("[sil]"));
        let (mut n_in, mut n_mix) = (0, 0);
        for (i, v) in group.iter().enumerate() {
            cat += &format!("[v{i}]");
            if v.src.is_empty() {
                fc += &format!("color=black:s={}x{}:r={FPS}:d={:.4},setsar=1,format=yuv420p[v{i}];", doc.w, doc.h, v.dur);
                continue;
            }
            c.args(["-ss", &format!("{:.4}", v.inp), "-t", &format!("{:.4}", v.dur), "-i"]).arg(std::path::absolute(&v.src)?);
            fc += &compose_chain(settings, v, n_in, v.dur, (doc.w, doc.h), &format!("v{i}")).await?;
            if v.has_audio && !v.muted {
                fc += &audio_chain(n_in, v.dur, v.gain_db, v.start - from, n_mix);
                mix += &format!("[m{n_mix}]");
                n_mix += 1;
            }
            n_in += 1;
        }
        fc += &format!("anullsrc=r=48000:cl=stereo,atrim=0:{total:.4}[sil];{cat}concat=n={}:v=1:a=0[vo];{mix}amix=inputs={}:normalize=0:duration=first[ao]", group.len(), n_mix + 1);
        let name = format!("bagian{n}.mkv");
        std::fs::write(work.join("bagian.txt"), &fc)?;
        let flag = proc::filter_file(&settings.ffmpeg_path).await;
        c.current_dir(work).args([flag, "bagian.txt", "-map", "[vo]", "-map", "[ao]", "-r", &FPS.to_string(), "-t", &format!("{total:.4}")])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "15", "-c:a", "pcm_s16le"]).arg(&name);
        proc::run(c, Duration::from_secs(3600), "FFmpeg menyatukan potongan").await?;
        let src = std::path::absolute(work.join(name))?.to_string_lossy().into_owned();
        out.push(VideoItem { start: from, ..VideoItem::new(src, total, total, Look::Cover, true) });
    }
    doc.video = out;
    Ok(doc)
}

async fn render_ffmpeg(settings: &Settings, doc: &Doc, watermark: Option<&Path>, output: &Path, work: &Path) -> Result<()> {
    std::fs::write(work.join("klip.ass"), build_ass(doc))?;
    write_fonts(&work.join("font"))?;
    let mut c = proc::cmd(&settings.ffmpeg_path);
    // `ass=` memakai nama relatif agar path Windows tidak perlu di-escape di dalam filter.
    c.current_dir(work).args(["-v", "error", "-y"]);
    let size = (doc.w, doc.h);
    let mut n_in = 0;
    let (mut fc, mut cat) = (String::new(), String::new());
    let (mut voice, mut music) = (vec![], vec![]);
    let mut n_mix = 0;
    let total = doc.duration();
    for (i, v) in doc.video.iter().enumerate() {
        cat += &format!("[v{i}]");
        if v.src.is_empty() {
            fc += &format!("color=black:s={}x{}:r={FPS}:d={:.4},setsar=1,format=yuv420p[v{i}];", doc.w, doc.h, v.dur);
            continue;
        }
        c.args(["-ss", &format!("{:.4}", v.inp), "-t", &format!("{:.4}", v.dur), "-i"]).arg(std::path::absolute(&v.src)?);
        fc += &compose_chain(settings, v, n_in, v.dur, size, &format!("v{i}")).await?;
        if v.has_audio && !v.muted {
            fc += &audio_chain(n_in, v.dur, v.gain_db, v.start, n_mix);
            voice.push(format!("[m{n_mix}]"));
            n_mix += 1;
        }
        n_in += 1;
    }
    for a in &doc.audio {
        c.args(["-ss", &format!("{:.4}", a.inp), "-t", &format!("{:.4}", a.dur), "-i"]).arg(std::path::absolute(&a.src)?);
        fc += &audio_chain(n_in, a.dur, a.gain_db, a.start, n_mix);
        if a.duck { &mut music } else { &mut voice }.push(format!("[m{n_mix}]"));
        n_in += 1;
        n_mix += 1;
    }
    let tail = (total - doc.video_end()).max(0.0);
    fc += &format!("{cat}concat=n={}:v=1:a=0,tpad=stop_mode=add:stop_duration={tail:.4}{}[c0];", doc.video.len(), if doc.tracks.video.hide { ",drawbox=t=fill:color=black" } else { "" });
    let mut cur = String::from("c0");
    for (n, o) in doc.overlay.iter().enumerate() {
        if o.gif {
            c.args(["-ignore_loop", "0", "-t", &format!("{:.4}", o.dur), "-i"]);
        } else if o.video {
            c.args(["-ss", &format!("{:.4}", o.inp), "-t", &format!("{:.4}", o.dur), "-i"]);
        } else {
            c.args(["-loop", "1", "-framerate", "30", "-t", &format!("{:.4}", o.dur), "-i"]);
        }
        c.arg(std::path::absolute(&o.src)?);
        let input = n_in;
        n_in += 1;
        let mask = if o.mask.is_empty() && o.cut.is_none() {
            None
        } else {
            let (w, h) = overlay_size(o, size);
            c.args(["-loop", "1", "-framerate", "30", "-t", &format!("{:.4}", o.dur), "-i"]).arg(crate::motion::mask_file(settings, o.cut.as_ref(), &o.mask, w, h, false)?);
            n_in += 1;
            Some(n_in - 1)
        };
        let (chain, pos) = overlay_chain(o, input, mask, size, n);
        fc += &chain;
        if o.blend.is_empty() {
            fc += &format!("[{cur}][o{n}]{pos}[c{}];", n + 1);
        } else {
            // Lapisan ditaruh di kanvas bening, dicampur dengan gambar di bawahnya, lalu dibatasi oleh alfanya sendiri.
            let (w, h) = size;
            fc += &format!("color=black@0:s={w}x{h}:r={FPS}:d={total:.4},format=rgba[bk{n}];[bk{n}][o{n}]{pos}:format=auto,format=rgba,split[bl{n}][bm{n}];[bl{n}]format=gbrp[bn{n}];[bm{n}]alphaextract,format=gbrp[bo{n}];\
[{cur}]format=gbrp,split[bp{n}][bq{n}];[bp{n}][bn{n}]blend=all_mode={}[br{n}];[bq{n}][br{n}][bo{n}]maskedmerge,format=yuv420p[c{}];", o.blend, n + 1);
        }
        cur = format!("c{}", n + 1);
        if o.video && o.has_audio && !o.muted {
            fc += &audio_chain(input, o.dur, o.gain_db, o.start, n_mix);
            voice.push(format!("[m{n_mix}]"));
            n_mix += 1;
        }
    }
    let mix = |l: &[String], extra: &str| format!("{}{extra}amix=inputs={}:normalize=0:duration=longest", l.concat(), l.len() + usize::from(!extra.is_empty()));
    fc += &format!("anullsrc=r=48000:cl=stereo,atrim=0:{total:.4}[sil];");
    if music.is_empty() || voice.is_empty() {
        voice.append(&mut music);
        fc += &mix(&voice, "[sil]");
    } else {
        // Musik dipelankan mengikuti suara utama.
        fc += &format!("{},asplit[vo1][vo2];{}[mu];", mix(&voice, "[sil]"), mix(&music, ""));
        fc += "[mu][vo2]sidechaincompress=threshold=0.03:ratio=9:attack=60:release=500[mud];[vo1][mud]amix=inputs=2:normalize=0:duration=first";
    }
    fc += &if n_mix > 0 { format!(",loudnorm=I=-14:TP=-1.5,aresample=48000,atrim=0:{total:.4}[ao];") } else { format!(",atrim=0:{total:.4}[ao];") };
    if let Some(img) = watermark {
        c.arg("-i").arg(std::path::absolute(img)?);
        fc += &format!("[{n_in}:v]format=rgba,colorchannelmixer=aa=0.45[wm];[{cur}][wm]overlay=(W-w)/2:H/10[vw];");
        cur = "vw".into();
    }
    fc += &format!("[{cur}]ass=klip.ass:fontsdir=font,format=yuv420p[vf]");
    // Banyak lapisan bisa melewati batas panjang perintah Windows, jadi filter ditulis ke berkas.
    std::fs::write(work.join("filter.txt"), &fc)?;
    let flag = proc::filter_file(&settings.ffmpeg_path).await;
    c.args([flag, "filter.txt", "-map", "[vf]", "-map", "[ao]", "-r", &FPS.to_string(), "-t", &format!("{total:.4}")])
        .args(["-c:v", "libx264", "-preset", "medium", "-crf", "20", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"])
        .arg(std::path::absolute(output)?);
    proc::run(c, Duration::from_secs(3600), "FFmpeg render").await?;
    Ok(())
}

fn audio_chain(input: usize, dur: f64, gain: f64, start: f64, n: usize) -> String {
    let ms = (start * 1000.0).round() as u64;
    format!("[{input}:a]aresample=48000,aformat=channel_layouts=stereo,atrim=0:{dur:.4},asetpts=PTS-STARTPTS,volume={gain}dB,adelay={ms}|{ms}[m{n}];")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::{Role, Segment};

    fn w(start: f64, end: f64, text: &str) -> Word {
        Word { start, end, text: text.into() }
    }

    fn plan() -> Plan {
        Plan {
            hook: "Tes {hook}".into(),
            segments: vec![
                Segment { start: 10.0, end: 12.0, role: Role::Setup, emphasis: false },
                Segment { start: 20.0, end: 22.0, role: Role::Reaction, emphasis: true },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn subtitles_follow_joined_timeline() {
        let words = vec![w(10.0, 10.4, "halo"), w(10.4, 10.8, "[Musik]"), w(15.0, 15.4, "buang"), w(20.5, 21.0, "gila"), w(21.0, 21.5, "menang")];
        let s = subtitles(&plan(), &words);
        assert_eq!(s.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), ["HALO", "GILA MENANG"]);
        assert!((s[1].start - 2.5).abs() < 1e-6 && s[1].emphasis);
        assert!(s.windows(2).all(|p| p[0].end <= p[1].start + 1e-9));
    }

    #[test]
    fn ass_uses_doc_text() {
        let mut d = Doc::default();
        d.push_text(TextItem { color: "#ffd60a".into(), pop: true, ..TextItem::new("Tes {hook}", 1.0, 2.0, 90.0, 0.5) });
        let a = build_ass(&d);
        assert!(a.contains("0:00:01.00,0:00:03.00,T") && a.contains("Tes (hook)") && a.contains("&H0ad6ff&"), "{a}");
    }

    #[test]
    fn title_lines_do_not_overlap() {
        let style = TextStyle { font: COMIC.into(), accent: vec![0], ..Default::default() };
        let mut d = Doc::default();
        d.push_text(TextItem { style, ..TextItem::new("KUCING HITAM\nJANGAN", 0.0, 1.0, 100.0, 0.5) });
        let a = build_ass(&d);
        assert!(a.matches("\\pos(").count() == 2 && a.contains("\\pos(540,912)") && a.contains("\\pos(540,1008)"), "{a}");
    }

    #[test]
    fn kinetic_words_appear_when_spoken() {
        let style = TextStyle { anim: "kinetik".into(), times: vec![0.0, 0.4], ..Default::default() };
        let mut d = Doc::default();
        d.push_text(TextItem { style, ..TextItem::new("KUCING HITAM", 1.0, 1.0, 90.0, 0.5) });
        let a = build_ass(&d);
        let l: Vec<&str> = a.lines().filter(|l| l.starts_with("Dialogue")).collect();
        assert_eq!(l.len(), 2, "{a}");
        assert!(l[0].contains("0:00:01.00,0:00:01.40") && l[0].contains("{\\alpha&HFF&}HITAM"), "{a}");
        assert!(l[1].contains("0:00:01.40,0:00:02.00") && !l[1].contains("alpha&HFF"), "{a}");
        assert_eq!(accents("KUCING HITAM INI JANGAN SAMPAI SALAH LANGKAH"), [0, 6]);
    }

    #[test]
    fn lanes_avoid_overlap() {
        assert_eq!(lanes(&[(0.0, 5.0), (0.0, 1.0), (1.0, 1.0), (5.0, 1.0)]), [0, 1, 1, 0]);
    }
}
