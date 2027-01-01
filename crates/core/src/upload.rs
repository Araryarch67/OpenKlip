//! Pemeriksaan dan perapian video sebelum diunggah, supaya tidak baru ketahuan salah setelah ditolak platform.

use crate::config::Settings;
use crate::openpost::mime;
use crate::proc;
use crate::render::{MediaInfo, probe};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PLATFORMS: &[&str] = &["youtube", "facebook", "instagram"];
/// Batas Instagram Reels, disisakan sedikit.
const IG_BYTES: u64 = 290_000_000;
/// Batas Facebook Reels lewat API, dalam detik.
pub const FB_MAX: f64 = 90.0;
/// Yang lewat sedikit dipercepat halus (paling banyak 12%) supaya muat tanpa ada cerita yang terpotong.
const FB_STRETCH: f64 = 1.12;
const THUMB_BYTES: usize = 2_000_000;

/// Alasan video ini tidak bisa dikirim ke platform itu, dalam kalimat untuk pengguna.
pub fn problem(platform: &str, m: &MediaInfo) -> Option<String> {
    let d = m.duration;
    let clock = |s: f64| format!("{}:{:02}", s as u64 / 60, s as u64 % 60);
    match platform {
        "facebook" if d > FB_MAX * FB_STRETCH => Some(format!("Facebook Reels paling panjang 90 detik, videomu {}", clock(d))),
        "instagram" if d > 900.0 => Some(format!("Instagram Reels paling panjang 15 menit, videomu {}", clock(d))),
        "facebook" | "instagram" if d < 3.0 => Some("Videonya terlalu pendek, minimal 3 detik".into()),
        "youtube" if d > 12.0 * 3600.0 => Some("YouTube menerima paling panjang 12 jam".into()),
        _ => None,
    }
}

/// Video ini tampil sebagai video biasa di YouTube, bukan Shorts.
pub fn regular(m: &MediaInfo) -> bool {
    m.duration > 180.5 || m.width > m.height
}

/// Di bawah ini videonya dijadikan Shorts; YouTube sendiri hanya menerima Shorts sampai 3 menit, jadi yang lebih panjang dipecah.
pub const SHORT_UNDER: f64 = 600.0;

/// Jumlah Shorts dari video ini; 0 = biarkan apa adanya.
fn parts(m: &MediaInfo) -> usize {
    if !regular(m) || m.duration >= SHORT_UNDER || m.duration < 3.0 { 0 } else { (m.duration / if m.duration > 180.5 { 175.0 } else { 181.0 }).ceil() as usize }
}

/// Titik potong di dekat pembagian rata, digeser ke jeda bicara terdekat selama tiap bagian tetap di bawah 3 menit.
fn cuts(total: f64, n: usize, quiet: &[(f64, f64)]) -> Vec<f64> {
    let mut out = vec![0.0];
    for i in 1..n {
        let from = out[i - 1];
        let left = (n - i) as f64;
        let even = from + (total - from) / (left + 1.0);
        let (lo, hi) = ((total - left * 179.0).max(from + 1.0), from + 179.0);
        let near = quiet.iter().map(|(a, b)| (a + b) / 2.0).filter(|t| *t >= lo && *t <= hi && (t - even).abs() <= 25.0).min_by(|a, b| (a - even).abs().total_cmp(&(b - even).abs()));
        out.push(near.unwrap_or(even.clamp(lo, hi)));
    }
    out.push(total);
    out
}

/// Jadikan video di bawah 10 menit sebagai Shorts: dibuat tegak dengan latar buram, dan dipecah bila lewat 3 menit.
pub async fn shorts(s: &Settings, path: &Path) -> Result<Vec<PathBuf>> {
    let m = probe(s, path).await.context("videonya tidak bisa dibaca")?;
    let n = parts(&m);
    if n == 0 {
        return Ok(vec![path.into()]);
    }
    let dir = s.output_dir.join("shorts");
    std::fs::create_dir_all(&dir)?;
    let quiet = if n > 1 && m.audio_codec.is_some() { crate::fx::silences(s, &path.to_string_lossy(), 0.0, m.duration, 0.35).await.unwrap_or_default() } else { vec![] };
    let at = cuts(m.duration, n, &quiet);
    // Nama ikut isi berkasnya, jadi video yang diganti tidak memakai hasil lama.
    let key = crate::fx::cache(s, &"shorts", &path.to_string_lossy(), "mp4")?;
    let key = key.file_stem().map(|x| x.to_string_lossy()[..8].to_string()).unwrap_or_default();
    let stem: String = path.file_stem().map(|x| x.to_string_lossy().chars().take(60).collect()).unwrap_or_default();
    let vf = if m.width > m.height {
        "split[a][b];[a]scale=270:480:force_original_aspect_ratio=increase,crop=270:480,gblur=sigma=12,eq=brightness=-0.12,scale=1080:1920,setsar=1[c];[b]scale=1080:-2,setsar=1[d];[c][d]overlay=(W-w)/2:(H-h)/2,format=yuv420p"
    } else {
        "scale=w='min(1080,iw)':h='min(1920,ih)':force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1,format=yuv420p"
    };
    let mut out = vec![];
    for (i, w) in at.windows(2).enumerate() {
        let file = std::path::absolute(dir.join(format!("{stem}-{key}-{}.mp4", i + 1)))?;
        if !file.exists() {
            let part = file.with_extension("sebagian.mp4");
            let mut c = proc::cmd(&s.ffmpeg_path);
            c.args(["-v", "error", "-y", "-threads", "2", "-ss", &format!("{:.3}", w[0]), "-t", &format!("{:.3}", w[1] - w[0]), "-i"]).arg(path)
                .args(["-filter_complex", &format!("[0:v:0]{}{vf}[v]", if m.fps > 60.5 { "fps=60," } else { "" }), "-map", "[v]", "-map", "0:a:0?", "-c:v", "libx264", "-preset", "veryfast", "-crf", "19", "-threads", "4"])
                .args(["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart"]).arg(&part);
            proc::run(c, Duration::from_secs(3600), "FFmpeg membuat Shorts").await?;
            std::fs::rename(&part, &file)?;
        }
        out.push(file);
    }
    Ok(out)
}

/// Apa yang harus dirapikan supaya Facebook dan Instagram menerimanya; YouTube menerima hampir semua format.
fn untidy(platform: &str, m: &MediaInfo, path: &Path, size: u64) -> bool {
    platform != "youtube"
        && (!["video/mp4", "video/quicktime"].contains(&mime(path)) || !["h264", "hevc"].contains(&m.video_codec.as_str())
            || m.audio_codec.as_deref().is_some_and(|a| a != "aac") || m.fps > 60.5 || m.width.min(m.height) > 1080 || m.width.max(m.height) > 1920
            || (platform == "instagram" && size > IG_BYTES))
}

pub async fn check(s: &Settings, path: &Path) -> Result<Value> {
    let size = std::fs::metadata(path).context("berkas tidak ditemukan")?.len();
    if !mime(path).starts_with("video/") {
        bail!("pilih berkas video");
    }
    let m = probe(s, path).await.context("videonya tidak bisa dibaca")?;
    if m.duration <= 0.0 {
        bail!("panjang videonya tidak terbaca");
    }
    let problems: serde_json::Map<String, Value> = PLATFORMS.iter().filter_map(|p| Some((p.to_string(), json!(problem(p, &m)?)))).collect();
    let name = path.file_stem().map(|n| n.to_string_lossy().replace(['_', '-', '.'], " ")).unwrap_or_default();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(json!({"path":path,"size":size,"duration":m.duration,"width":m.width,"height":m.height,"regular":regular(&m),"parts":parts(&m),"problems":problems,
        "tidy":PLATFORMS.iter().any(|p| untidy(p, &m, path, size)),"title":name.chars().take(100).collect::<String>()}))
}

/// Percepatan supaya video ini muat di Facebook Reels; `None` bila memang sudah muat.
fn hurry(platform: &str, d: f64) -> Option<f64> {
    (platform == "facebook" && d > FB_MAX - 0.2 && d <= FB_MAX * FB_STRETCH).then(|| d / (FB_MAX - 0.5))
}

/// Buang semua salinan rapi klip ini.
pub fn forget_tidy(s: &Settings, clip: i64) {
    for p in [tidy_path(s, clip), tidy_path(s, clip).with_file_name(format!("{clip}-fb.mp4"))] {
        std::fs::remove_file(p).ok();
    }
}

/// Tempat versi rapi disimpan selama video ini belum selesai dikirim.
pub fn tidy_path(s: &Settings, clip: i64) -> PathBuf {
    s.work_dir.join("unggah").join(format!("{clip}.mp4"))
}

/// Versi yang diterima platform: berkas aslinya, atau salinan H.264/AAC bila formatnya tidak cocok.
pub async fn tidy(s: &Settings, platform: &str, path: &Path, clip: i64) -> Result<PathBuf> {
    let mut out = tidy_path(s, clip);
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    // Berkas yang tidak terbaca dibiarkan; platformnya yang akan menjelaskan.
    let Ok(m) = probe(s, path).await else { return Ok(path.into()) };
    let fast = hurry(platform, m.duration);
    if fast.is_some() {
        out.set_file_name(format!("{clip}-fb.mp4"));
    }
    if fast.is_none() && !untidy(platform, &m, path, size) {
        return Ok(path.into());
    }
    if out.exists() {
        return Ok(out);
    }
    std::fs::create_dir_all(out.parent().context("folder kerja")?)?;
    let part = out.with_extension("sebagian.mp4");
    let (w, h) = if m.width > m.height { (1920, 1080) } else { (1080, 1920) };
    let kbps = ((IG_BYTES as f64 * 8.0 / 1000.0 / m.duration.max(1.0)) * 0.93 - 160.0).clamp(300.0, 10_000.0);
    let fps = match fast {
        Some(k) => format!("setpts=PTS/{k:.5},fps={},", if (23.0..60.5).contains(&m.fps) { m.fps.round() } else { 30.0 }),
        None if m.fps > 60.5 || m.fps < 23.0 => "fps=30,".into(),
        None => String::new(),
    };
    let mut c = proc::cmd(&s.ffmpeg_path);
    c.args(["-v", "error", "-y", "-threads", "2", "-i"]).arg(path).args(["-map", "0:v:0", "-map", "0:a:0?", "-vf"])
        .arg(format!("{fps}scale=w='min({w},iw)':h='min({h},ih)':force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1,format=yuv420p"));
    if let Some(k) = fast.filter(|_| m.audio_codec.is_some()) {
        c.args(["-af", &format!("atempo={k:.5}")]);
    }
    c.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "19", "-threads", "4", "-maxrate", &format!("{kbps:.0}k"), "-bufsize", &format!("{:.0}k", kbps * 1.5)])
        .args(["-c:a", "aac", "-b:a", "160k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart"]).arg(&part);
    proc::run(c, Duration::from_secs(3600), "FFmpeg merapikan video").await?;
    std::fs::rename(&part, &out)?;
    Ok(out)
}

/// Salinan thumbnail yang memenuhi batas YouTube: JPEG, paling besar 2 MB.
pub fn thumbnail(path: &Path) -> Result<PathBuf> {
    let img = image::open(path).context("gambar thumbnail tidak bisa dibaca")?;
    let (w, h) = if img.height() > img.width() { (1080, 1920) } else { (1280, 1280) };
    let img = image::DynamicImage::ImageRgb8(img.resize(w, h, image::imageops::FilterType::Lanczos3).to_rgb8());
    let mut out = vec![];
    for q in [90, 75, 55] {
        out.clear();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).encode_image(&img)?;
        if out.len() <= THUMB_BYTES {
            break;
        }
    }
    let dir = crate::paths::data_dir().join("pustaka");
    std::fs::create_dir_all(&dir)?;
    let p = dir.join(format!("thumbnail-{}.jpg", uuid::Uuid::new_v4().simple()));
    std::fs::write(&p, out)?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(duration: f64, width: u32, height: u32, codec: &str) -> MediaInfo {
        MediaInfo { duration, width, height, fps: 30.0, video_codec: codec.into(), audio_codec: Some("aac".into()) }
    }

    #[test]
    fn explains_limits_per_platform() {
        let m = info(120.0, 1080, 1920, "h264");
        assert!(problem("facebook", &m).unwrap().contains("2:00") && problem("instagram", &m).is_none() && problem("youtube", &m).is_none());
        assert!(problem("instagram", &info(2.0, 1, 1, "h264")).is_some() && problem("instagram", &info(1000.0, 1, 1, "h264")).is_some());
        assert!(!regular(&m) && regular(&info(60.0, 1920, 1080, "h264")) && regular(&info(200.0, 1080, 1920, "h264")));
    }

    #[test]
    fn short_videos_become_shorts() {
        let p = |d, w, h| parts(&info(d, w, h, "h264"));
        assert_eq!((p(60.0, 1080, 1920), p(60.0, 1920, 1080), p(200.0, 1080, 1920), p(599.0, 1920, 1080), p(600.0, 1920, 1080)), (0, 1, 2, 4, 0));
        for (d, q) in [(599.0, vec![]), (400.0, vec![(130.0, 131.0), (262.0, 263.0)]), (539.0, vec![(150.0, 151.0), (200.0, 201.0)])] {
            let c = cuts(d, p(d, 1920, 1080), &q);
            assert!(c.windows(2).all(|w| w[1] - w[0] > 1.0 && w[1] - w[0] < 180.0) && c[c.len() - 1] == d, "{c:?}");
        }
        assert_eq!(cuts(400.0, 3, &[(130.0, 131.0), (262.0, 263.0)])[1], 130.5);
    }

    #[tokio::test]
    async fn splits_a_wide_video_into_vertical_parts() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings { work_dir: d.path().join("kerja"), output_dir: d.path().join("hasil"), ..Default::default() };
        let src = d.path().join("lebar.mp4");
        let mut c = proc::cmd(&s.ffmpeg_path);
        c.args(["-v", "error", "-f", "lavfi", "-i", "testsrc=s=320x180:r=5:d=200", "-f", "lavfi", "-i", "sine=d=200", "-shortest", "-c:v", "libx264", "-preset", "ultrafast"]).arg(&src);
        proc::run(c, Duration::from_secs(120), "bahan uji").await.unwrap();
        let l = shorts(&s, &src).await.unwrap();
        assert_eq!(l.len(), 2);
        let mut sum = 0.0;
        for f in &l {
            let m = probe(&s, f).await.unwrap();
            assert!((m.width, m.height) == (1080, 1920) && !regular(&m) && m.audio_codec.is_some());
            sum += m.duration;
        }
        assert!((sum - 200.0).abs() < 0.6, "{sum}");
    }

    #[test]
    fn only_meta_needs_tidy_files() {
        let (ok, vp9) = (info(60.0, 1080, 1920, "h264"), info(60.0, 1080, 1920, "vp9"));
        let (mp4, webm) = (Path::new("a.mp4"), Path::new("a.webm"));
        assert!(!untidy("facebook", &ok, mp4, 1) && untidy("facebook", &vp9, mp4, 1) && untidy("instagram", &ok, webm, 1));
        assert!(!untidy("youtube", &vp9, webm, u64::MAX) && untidy("instagram", &ok, mp4, IG_BYTES + 1) && !untidy("facebook", &ok, mp4, IG_BYTES + 1));
        assert!(untidy("facebook", &info(60.0, 2160, 3840, "h264"), mp4, 1));
    }

    #[tokio::test]
    async fn tidies_a_webm_and_reuses_the_result() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings { work_dir: d.path().join("kerja"), ..Default::default() };
        let src = d.path().join("Video_keren-ku.webm");
        let mut c = proc::cmd(&s.ffmpeg_path);
        c.args(["-v", "error", "-f", "lavfi", "-i", "testsrc=s=2160x3840:r=10:d=1", "-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8"]).arg(&src);
        proc::run(c, Duration::from_secs(120), "bahan uji").await.unwrap();
        let v = check(&s, &src).await.unwrap();
        assert_eq!((v["title"].as_str(), v["tidy"].as_bool(), v["regular"].as_bool()), (Some("Video keren ku"), Some(true), Some(false)));
        assert!(v["problems"]["facebook"].is_string() && v["problems"]["youtube"].is_null());
        assert_eq!(tidy(&s, "youtube", &src, 1).await.unwrap(), src);
        let out = tidy(&s, "facebook", &src, 1).await.unwrap();
        let m = probe(&s, &out).await.unwrap();
        assert_eq!((m.width, m.height, m.video_codec.as_str()), (1080, 1920, "h264"));
        let t = std::fs::metadata(&out).unwrap().modified().unwrap();
        assert_eq!(tidy(&s, "instagram", &src, 1).await.unwrap(), out);
        assert_eq!(std::fs::metadata(&out).unwrap().modified().unwrap(), t);
    }

    /// Sedikit lewat 90 detik dipercepat halus, bukan ditolak atau dipotong.
    #[tokio::test]
    async fn facebook_gets_a_version_under_ninety_seconds() {
        assert!(problem("facebook", &info(98.0, 1080, 1920, "h264")).is_none() && problem("instagram", &info(98.0, 1080, 1920, "h264")).is_none());
        assert!(problem("facebook", &info(102.0, 1080, 1920, "h264")).unwrap().contains("90 detik"));
        assert_eq!((hurry("facebook", 88.0), hurry("instagram", 98.0)), (None, None));
        let d = tempfile::tempdir().unwrap();
        let s = Settings { work_dir: d.path().into(), ..Default::default() };
        let src = d.path().join("a.mp4");
        let mut c = proc::cmd(&s.ffmpeg_path);
        c.args(["-v", "error", "-f", "lavfi", "-i", "color=c=red:s=108x192:r=30:d=97", "-f", "lavfi", "-i", "sine=d=97", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"]).arg(&src);
        proc::run(c, Duration::from_secs(60), "contoh").await.unwrap();
        let out = tidy(&s, "facebook", &src, 7).await.unwrap();
        let m = probe(&s, &out).await.unwrap();
        assert!((88.0..90.0).contains(&m.duration), "{}", m.duration);
        assert_eq!(tidy(&s, "instagram", &src, 7).await.unwrap(), src);
        forget_tidy(&s, 7);
        assert!(!out.exists());
    }
}
