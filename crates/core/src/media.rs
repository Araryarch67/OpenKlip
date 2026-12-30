//! Akses media dan transkrip. Media hanya dari pustaka lokal atau kanal yang memberi izin.

use crate::config::{ChannelConfig, MediaPolicy, Settings};
use crate::proc;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Transcript {
    pub cues: Vec<Cue>,
    /// Kata bertimestamp (dari tag inline VTT, atau dibagi rata per cue).
    pub words: Vec<Word>,
}

pub const VIDEO_EXT: &[&str] = &["mp4", "mkv", "webm", "mov", "m4v", "ts"];
pub const SUB_EXT: &[&str] = &["vtt", "srt", "json"];

fn parse_ts(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.len() {
        3 => (parts[0].parse::<f64>().ok()?, parts[1].parse::<f64>().ok()?, parts[2].parse::<f64>().ok()?),
        2 => (0.0, parts[0].parse::<f64>().ok()?, parts[1].parse::<f64>().ok()?),
        1 => (0.0, 0.0, parts[0].parse::<f64>().ok()?),
        _ => return None,
    };
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Format `HH:MM:SS`, `MM:SS`, atau detik → detik.
pub fn parse_timestamp(s: &str) -> Option<f64> {
    parse_ts(s)
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '<' => depth += 1,
            '>' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&gt;", ">").replace("&lt;", "<").replace("&nbsp;", " ")
}

/// Kata dengan timestamp inline gaya YouTube: `kata<00:00:01.200><c> lain</c>`.
fn inline_words(line: &str, cue_start: f64, cue_end: f64) -> Option<Vec<Word>> {
    if !line.contains("><c>") && !line.contains("<c>") {
        return None;
    }
    let mut words = vec![];
    let mut t = cue_start;
    let mut rest = line;
    let mut pending = String::new();
    while !rest.is_empty() {
        if let Some(i) = rest.find('<') {
            pending.push_str(&rest[..i]);
            let j = rest[i..].find('>').map(|j| i + j)?;
            let tag = &rest[i + 1..j];
            if let Some(ts) = parse_ts(tag).filter(|_| tag.contains(':')) {
                let text = strip_tags(&pending).trim().to_string();
                if !text.is_empty() {
                    words.push(Word { start: t, end: ts, text });
                }
                pending.clear();
                t = ts;
            }
            rest = &rest[j + 1..];
        } else {
            pending.push_str(rest);
            rest = "";
        }
    }
    let text = strip_tags(&pending).trim().to_string();
    if !text.is_empty() {
        words.push(Word { start: t, end: cue_end.max(t + 0.2), text });
    }
    Some(words.into_iter().flat_map(split_word_group).collect())
}

fn split_word_group(w: Word) -> Vec<Word> {
    let parts: Vec<&str> = w.text.split_whitespace().collect();
    if parts.len() <= 1 {
        return vec![w];
    }
    let step = (w.end - w.start) / parts.len() as f64;
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| Word { start: w.start + step * i as f64, end: w.start + step * (i + 1) as f64, text: p.to_string() })
        .collect()
}

/// Lama terpanjang satu kata terucap (detik).
const MAX_WORD: f64 = 1.2;

pub fn parse_vtt_or_srt(raw: &str) -> Transcript {
    let mut cues: Vec<Cue> = vec![];
    let mut words: Vec<Word> = vec![];
    let mut has_inline = false;
    let lines: Vec<&str> = raw.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some((a, b)) = line.split_once("-->") {
            let start = parse_ts(a);
            let end = parse_ts(b.split_whitespace().next().unwrap_or(""));
            i += 1;
            let mut text_lines = vec![];
            while i < lines.len() && !lines[i].trim().is_empty() {
                text_lines.push(lines[i]);
                i += 1;
            }
            let (Some(start), Some(end)) = (start, end) else { continue };
            for tl in &text_lines {
                if let Some(ws) = inline_words(tl, start, end) {
                    has_inline = true;
                    words.extend(ws);
                }
            }
            // Caption bergulir YouTube mengulang baris sebelumnya; ambil baris terakhir yang baru.
            let text = text_lines
                .iter()
                .map(|l| strip_tags(l).trim().to_string())
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>();
            let Some(last) = text.last().cloned() else { continue };
            if end - start < 0.05 {
                continue;
            }
            if let Some(prev) = cues.last_mut()
                && prev.text == last
            {
                prev.end = prev.end.max(end);
                continue;
            }
            let joined = if text.len() > 1 && cues.last().map(|p| p.text == text[0]).unwrap_or(false) {
                last
            } else {
                text.join(" ")
            };
            cues.push(Cue { start, end, text: joined });
        } else {
            i += 1;
        }
    }
    if !has_inline {
        words = cues
            .iter()
            .flat_map(|c| split_word_group(Word { start: c.start, end: c.end, text: c.text.clone() }))
            .collect();
    }
    words.sort_by(|a, b| a.start.total_cmp(&b.start));
    words.dedup_by(|b, a| a.text == b.text && (a.start - b.start).abs() < 0.01);
    // Kata terakhir caption YouTube bertahan sampai caption berikutnya, bisa belasan detik.
    for w in &mut words {
        w.end = w.end.min(w.start + MAX_WORD);
    }
    Transcript { cues, words }
}

pub fn parse_json_transcript(raw: &str) -> Result<Transcript> {
    #[derive(Deserialize)]
    struct Seg {
        start: f64,
        end: f64,
        text: String,
        #[serde(default)]
        words: Vec<WordIn>,
    }
    #[derive(Deserialize)]
    struct WordIn {
        start: f64,
        end: f64,
        #[serde(alias = "word")]
        text: String,
    }
    let v: serde_json::Value = serde_json::from_str(raw)?;
    let segs_v = if v.is_array() { v } else { v["segments"].clone() };
    let segs: Vec<Seg> = serde_json::from_value(segs_v).context("transkrip JSON: perlu array {start,end,text}")?;
    let mut t = Transcript::default();
    for s in segs {
        if s.words.is_empty() {
            t.words.extend(split_word_group(Word { start: s.start, end: s.end, text: s.text.trim().into() }));
        } else {
            t.words.extend(s.words.into_iter().map(|w| Word { start: w.start, end: w.end, text: w.text.trim().into() }));
        }
        t.cues.push(Cue { start: s.start, end: s.end, text: s.text.trim().into() });
    }
    Ok(t)
}

pub fn load_transcript(path: &Path) -> Result<Transcript> {
    let raw = std::fs::read_to_string(path).with_context(|| format!("membaca {}", path.display()))?;
    let t = if path.extension().and_then(|e| e.to_str()) == Some("json") {
        parse_json_transcript(&raw)?
    } else {
        parse_vtt_or_srt(&raw)
    };
    if t.cues.is_empty() {
        bail!("transkrip kosong: {}", path.display());
    }
    Ok(t)
}

/// Keluaran `whisper-cli -ojf`: waktu diambil per kata, dan baris dipecah di akhir kalimat atau jeda bicara.
pub fn parse_whisper_json(raw: &str) -> Result<Transcript> {
    let v: serde_json::Value = serde_json::from_str(raw).context("keluaran whisper")?;
    let mut t = Transcript::default();
    let mut fresh = true;
    for s in v["transcription"].as_array().into_iter().flatten() {
        for k in s["tokens"].as_array().into_iter().flatten() {
            let raw = k["text"].as_str().unwrap_or("");
            let text = raw.trim();
            if text.is_empty() || raw.starts_with("[_") {
                continue;
            }
            let at = |n: &str| k["offsets"][n].as_f64().unwrap_or(0.0) / 1000.0;
            let spoken = text.chars().any(char::is_alphanumeric);
            match t.words.last_mut().filter(|_| !raw.starts_with(' ') || !spoken) {
                Some(w) => {
                    w.text.push_str(text);
                    // Tanda baca mencakup jeda sesudah kata, jadi tidak ikut memperpanjangnya.
                    if spoken {
                        w.end = at("to");
                    }
                }
                None if spoken => t.words.push(Word { start: at("from"), end: at("to").max(at("from") + 0.05), text: text.into() }),
                None => {}
            }
        }
    }
    for i in 0..t.words.len() {
        let w = &t.words[i];
        match t.cues.last_mut().filter(|_| !fresh) {
            Some(c) => {
                c.end = w.end;
                c.text = format!("{} {}", c.text, w.text);
            }
            None => t.cues.push(Cue { start: w.start, end: w.end, text: w.text.clone() }),
        }
        let len = t.cues.last().map(|c| c.end - c.start).unwrap_or(0.0);
        let gap = t.words.get(i + 1).map(|n| n.start - w.end).unwrap_or(0.0);
        fresh = w.text.ends_with(['.', '?', '!']) || gap > 0.6 || (len > 6.0 && (w.text.ends_with(',') || gap > 0.25)) || len > 12.0;
    }
    Ok(t)
}

impl Transcript {
    pub fn text_between(&self, a: f64, b: f64) -> String {
        self.cues.iter().filter(|c| c.end > a && c.start < b).map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    pub fn shifted(&self, offset: f64) -> Transcript {
        Transcript {
            cues: self.cues.iter().map(|c| Cue { start: c.start - offset, end: c.end - offset, text: c.text.clone() }).collect(),
            words: self.words.iter().map(|w| Word { start: w.start - offset, end: w.end - offset, text: w.text.clone() }).collect(),
        }
    }
}

pub fn find_by_stem(dir: &Path, id: &str, exts: &[&str]) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut hits: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            exts.contains(&ext.as_str()) && (name.starts_with(&format!("{id}.")) || name == id)
        })
        .collect();
    hits.sort();
    // Utamakan transkrip berbahasa Indonesia.
    hits.iter().find(|p| p.to_string_lossy().contains(".id")).cloned().or_else(|| hits.into_iter().next())
}

pub struct MediaAccess<'a> {
    pub settings: &'a Settings,
}

#[derive(Debug, Clone)]
pub enum MediaSource {
    /// File lokal lengkap.
    Local(PathBuf),
    /// Kanal mengizinkan pengambilan potongan via yt-dlp.
    Remote { url: String },
}

impl<'a> MediaAccess<'a> {
    pub fn new(settings: &'a Settings) -> Self {
        MediaAccess { settings }
    }

    pub fn media_for(&self, source_id: &str, ch: &ChannelConfig) -> Option<MediaSource> {
        if let Some(p) = find_by_stem(&self.settings.media_library_dir, source_id, VIDEO_EXT) {
            return Some(MediaSource::Local(p));
        }
        match ch.media_policy {
            MediaPolicy::YtDlpAllowed => {
                Some(MediaSource::Remote { url: format!("https://www.youtube.com/watch?v={source_id}") })
            }
            MediaPolicy::LocalOnly => None,
        }
    }

    pub fn local_transcript(&self, source_id: &str) -> Option<PathBuf> {
        find_by_stem(&self.settings.media_library_dir, source_id, SUB_EXT)
            .or_else(|| find_by_stem(&self.settings.work_dir.join("subs"), source_id, SUB_EXT))
    }

    /// Ambil transkrip: pustaka lokal dulu, lalu subtitle publik lewat yt-dlp (tanpa mengunduh video).
    pub async fn transcript(&self, source_id: &str) -> Result<Transcript> {
        if let Some(p) = self.local_transcript(source_id) {
            return load_transcript(&p);
        }
        let dir = self.settings.work_dir.join("subs");
        std::fs::create_dir_all(&dir)?;
        // Bahasa Indonesia dulu. YouTube membatasi permintaan terjemahan, jadi bahasa lain hanya diminta bila perlu,
        // dan galat satu bahasa tidak membatalkan bahasa yang sudah didapat.
        let mut last = None;
        for langs in ["id,id-orig", "en,en-orig"] {
            let mut c = proc::cmd(&self.settings.ytdlp_path);
            c.args(["--skip-download", "--write-subs", "--write-auto-subs", "--sub-langs", langs, "--sub-format", "vtt", "--no-warnings", "-o"])
                .arg(dir.join("%(id)s.%(ext)s"))
                .arg(format!("https://www.youtube.com/watch?v={source_id}"));
            let r = proc::run(c, Duration::from_secs(180), "yt-dlp subtitle").await;
            if let Some(p) = find_by_stem(&dir, source_id, SUB_EXT) {
                return load_transcript(&p);
            }
            last = r.err().or(last);
        }
        Err(last.unwrap_or_else(|| anyhow::anyhow!("transkrip tidak tersedia")))
    }

    /// Unduh potongan `[start,end]` dari sumber yang diizinkan.
    /// YouTube kadang menolak satu tautan (403); tiap percobaan meminta tautan baru.
    pub async fn fetch_section(&self, url: &str, start: f64, end: f64, out: &Path) -> Result<PathBuf> {
        for wait in [5, 20] {
            match self.fetch_once(url, start, end, out).await {
                Err(e) if format!("{e:#}").contains("403") => {
                    tracing::warn!("unduhan ditolak, dicoba lagi: {e:#}");
                    let _ = std::fs::remove_file(out);
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                }
                r => return r,
            }
        }
        self.fetch_once(url, start, end, out).await
    }

    /// Suara saja, untuk ditulis jadi teks. Jauh lebih kecil daripada videonya.
    pub async fn fetch_audio(&self, url: &str, start: f64, end: f64, out: &Path) -> Result<()> {
        let mut c = proc::cmd(&self.settings.ytdlp_path);
        c.args(["-f", "ba[ext=m4a]/ba/b", "--no-playlist", "--no-warnings", "--force-overwrites", "-o"]).arg(out);
        if start > 0.0 || end.is_finite() {
            c.arg("--download-sections").arg(format!("*{start:.2}-{}", if end.is_finite() { format!("{end:.2}") } else { "inf".into() }));
        }
        if Path::new(&self.settings.ffmpeg_path).components().count() > 1 {
            c.args(["--ffmpeg-location", &self.settings.ffmpeg_path]);
        }
        c.arg(url);
        proc::run(c, Duration::from_secs(1800), "yt-dlp suara").await?;
        if !out.exists() {
            bail!("suara video tidak ditemukan setelah unduh");
        }
        Ok(())
    }

    async fn fetch_once(&self, url: &str, start: f64, end: f64, out: &Path) -> Result<PathBuf> {
        let mut c = proc::cmd(&self.settings.ytdlp_path);
        c.args(["-f", "bv*[height<=1080]+ba/b[height<=1080]/b", "--merge-output-format", "mp4", "--no-warnings", "--force-keyframes-at-cuts", "--download-sections"])
            .arg(format!("*{:.2}-{:.2}", start, end))
            .arg("-o")
            .arg(out);
        // Nama polos ("ffmpeg") dicari yt-dlp sendiri di PATH; opsi ini hanya menerima lokasi berkas.
        if Path::new(&self.settings.ffmpeg_path).components().count() > 1 {
            c.args(["--ffmpeg-location", &self.settings.ffmpeg_path]);
        }
        c.arg(url);
        proc::run(c, Duration::from_secs(1800), "yt-dlp potongan media").await?;
        if !out.exists() {
            bail!("potongan media tidak ditemukan setelah unduh");
        }
        Ok(out.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_youtube_rolling_vtt() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:03.000 align:start\nhalo<00:00:01.500><c> semua</c><00:00:02.000><c> apa</c>\n\n00:00:03.000 --> 00:00:03.010\nhalo semua apa\n\n00:00:03.010 --> 00:00:05.000\nhalo semua apa\nkabar<00:00:04.000><c> kalian</c>\n";
        let t = parse_vtt_or_srt(vtt);
        assert_eq!(t.cues.len(), 2);
        assert_eq!(t.cues[1].text, "kabar kalian");
        assert_eq!(t.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), vec!["halo", "semua", "apa", "kabar", "kalian"]);
        assert!((t.words[1].start - 1.5).abs() < 1e-6);
    }

    #[test]
    fn last_word_does_not_linger() {
        let t = parse_vtt_or_srt("WEBVTT\n\n00:00:01.000 --> 00:00:15.000\nitu<00:00:01.400><c> apa?</c>\n");
        assert_eq!(t.words.len(), 2);
        assert!((t.words[1].end - 2.6).abs() < 1e-6, "{:?}", t.words);
    }

    #[test]
    fn parses_whisper_words() {
        let k = |t: &str, a: i64, b: i64| serde_json::json!({"text":t,"offsets":{"from":a,"to":b}});
        let v = serde_json::json!({"transcription":[{"tokens":[
            k("[_BEG_]", 0, 0), k(" Akhir", 300, 600), k("nya", 600, 900), k(",", 900, 2400), k(" menang", 2500, 3000), k("!", 3000, 3100), k(" Gila", 3200, 3600)]}]});
        let t = parse_whisper_json(&v.to_string()).unwrap();
        assert_eq!(t.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["Akhirnya,", "menang!", "Gila"]);
        assert_eq!((t.words[0].start, t.words[0].end), (0.3, 0.9));
        assert_eq!(t.cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["Akhirnya,", "menang!", "Gila"]);
    }

    #[test]
    fn parses_srt() {
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nAyo kita mulai\n\n2\n00:00:02,500 --> 00:00:04,000\nGila menang!\n";
        let t = parse_vtt_or_srt(srt);
        assert_eq!(t.cues.len(), 2);
        assert_eq!(t.words.len(), 5);
        assert_eq!(parse_timestamp("1:02:03"), Some(3723.0));
    }
}
