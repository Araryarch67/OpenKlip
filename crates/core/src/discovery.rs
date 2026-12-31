//! Penemuan: membaca metadata kanal publik. Akses media ada di `media.rs`, terpisah dari sini.

use crate::config::{ChannelConfig, Settings};
use crate::model::SourceEntry;
use crate::proc;
use anyhow::{Context, Result};
use chrono::{DateTime, TimeZone, Utc};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone)]
pub enum Discovery {
    /// Metadata publik lewat yt-dlp (`--flat-playlist` untuk daftar, `-J` untuk verifikasi).
    YtDlp { program: String },
    /// Data uji (mis. ekspor EtaKlip) untuk mencocokkan hasil pemilihan tanpa jaringan.
    Fixture(FixtureData),
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixtureData {
    pub now: Option<DateTime<Utc>>,
    /// Entri per kanal. Entri dengan `verified=false` akan dianggap terverifikasi saat `verify`.
    pub entries: Vec<FixtureEntry>,
    #[serde(default)]
    pub used_source_ids: Vec<String>,
    #[serde(default)]
    pub channel_turns: HashMap<String, DateTime<Utc>>,
    /// Hasil yang diharapkan EtaKlip (opsional) untuk dibandingkan.
    #[serde(default)]
    pub expected_order: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixtureEntry {
    #[serde(flatten)]
    pub entry: SourceEntry,
}

impl Discovery {
    pub fn from_settings(s: &Settings) -> Self {
        Discovery::YtDlp { program: s.ytdlp_path.clone() }
    }

    pub fn load_fixture(path: &PathBuf) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        Ok(Discovery::Fixture(serde_json::from_str(&raw).context("format fixture")?))
    }

    /// Daftar hingga `limit` entri live dari tab live kanal (terbaru dulu).
    pub async fn list_lives(&self, ch: &ChannelConfig, limit: u32) -> Result<Vec<SourceEntry>> {
        match self {
            Discovery::Fixture(f) => Ok(f
                .entries
                .iter()
                .filter(|e| e.entry.channel_id == ch.id)
                .take(limit as usize)
                .map(|e| SourceEntry { verified: false, ..e.entry.clone() })
                .collect()),
            Discovery::YtDlp { program } if ch.is_topic() => {
                // Tanpa bahasa: tanda "Streamed" hanya dikenali yt-dlp dalam bahasa Inggris.
                let mut c = proc::cmd(program);
                c.args(["--flat-playlist", "-J", "--no-warnings", "--extractor-args", "youtubetab:approximate_date", "--"]).arg(format!("ytsearch{limit}:{} live", ch.name.trim()));
                let out = proc::run(c, Duration::from_secs(180), "yt-dlp cari topik").await?;
                let v: Value = serde_json::from_slice(&out.stdout).context("JSON yt-dlp")?;
                Ok(parse_topic(&v, ch))
            }
            Discovery::YtDlp { program } => {
                let mut c = proc::cmd(program);
                c.args(["--flat-playlist", "-J", "--no-warnings", "--playlist-end"])
                    .arg(limit.to_string())
                    .args(["--extractor-args", "youtubetab:approximate_date", "--extractor-args", "youtube:lang=id"])
                    .arg(&ch.url);
                let out = proc::run(c, Duration::from_secs(180), "yt-dlp daftar channel").await?;
                let v: Value = serde_json::from_slice(&out.stdout).context("JSON yt-dlp")?;
                Ok(parse_flat_playlist(&v, &ch.id))
            }
        }
    }

    /// Verifikasi satu entri: status live, waktu selesai, like, ketersediaan transkrip.
    pub async fn verify(&self, e: &SourceEntry) -> Result<SourceEntry> {
        match self {
            Discovery::Fixture(f) => Ok(f
                .entries
                .iter()
                .find(|x| x.entry.id == e.id)
                .map(|x| SourceEntry { verified: true, list_index: e.list_index, ..x.entry.clone() })
                .unwrap_or_else(|| e.clone())),
            Discovery::YtDlp { program } => {
                let mut c = proc::cmd(program);
                c.args(["-J", "--skip-download", "--no-playlist", "--no-warnings", "--extractor-args", "youtube:lang=id"])
                    .arg(format!("https://www.youtube.com/watch?v={}", e.id));
                let out = proc::run(c, Duration::from_secs(120), "yt-dlp verifikasi").await?;
                let v: Value = serde_json::from_slice(&out.stdout)?;
                Ok(parse_video_info(&v, e))
            }
        }
    }
}

fn ts(v: &Value) -> Option<DateTime<Utc>> {
    v.as_i64().and_then(|t| Utc.timestamp_opt(t, 0).single())
}

/// Awalan ID kanal untuk video yang alamatnya ditempel pengguna.
pub const URL_CHANNEL: &str = "url:";

/// ID video dan detik awal (`t=`) dari alamat YouTube dalam bentuk apa pun.
pub fn video_of(link: &str) -> Option<(String, Option<f64>)> {
    let link = link.trim();
    let u = reqwest::Url::parse(&if link.contains("://") { link.to_string() } else { format!("https://{link}") }).ok()?;
    let host = u.host_str()?.trim_start_matches("www.").trim_start_matches("m.").trim_start_matches("music.");
    let parts: Vec<&str> = u.path_segments()?.collect();
    let q = |k: &str| u.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
    let id = match (host, parts.as_slice()) {
        ("youtu.be", [id, ..]) => id.to_string(),
        ("youtube.com" | "youtube-nocookie.com", ["watch", ..]) => q("v")?,
        ("youtube.com" | "youtube-nocookie.com", ["live" | "shorts" | "embed", id, ..]) => id.to_string(),
        _ => return None,
    };
    let ok = id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| (id, q("t").or_else(|| q("start")).and_then(|t| offset(&t))))
}

/// "90", "90s", atau "1h2m3s".
fn offset(t: &str) -> Option<f64> {
    let (mut sum, mut n) = (0.0, String::new());
    for c in t.chars() {
        if c.is_ascii_digit() {
            n.push(c);
            continue;
        }
        sum += std::mem::take(&mut n).parse::<f64>().ok()? * match c { 'h' => 3600.0, 'm' => 60.0, 's' => 1.0, _ => return None };
    }
    Some(sum + if n.is_empty() { 0.0 } else { n.parse().ok()? })
}

/// Hasil pencarian topik: hanya live yang sudah selesai dan judulnya memang menyebut topiknya, terbaru dulu.
fn parse_topic(v: &Value, ch: &ChannelConfig) -> Vec<SourceEntry> {
    let words = |t: &str| crate::db::normalize_title(t).split(' ').filter(|w| w.chars().count() > 1).map(String::from).collect::<Vec<_>>();
    let topic = words(&ch.name);
    let date: HashMap<&str, i64> = v["entries"].as_array().into_iter().flatten().filter_map(|e| Some((e["id"].as_str()?, e["timestamp"].as_i64()?))).collect();
    let mut out = parse_flat_playlist(v, &ch.id);
    out.retain(|e| {
        let t = words(&e.title);
        e.live_status.as_deref() == Some("was_live") && topic.iter().filter(|w| t.contains(w)).count() * 2 >= topic.len().max(1)
    });
    out.sort_by_key(|e| std::cmp::Reverse(date.get(e.id.as_str()).copied().unwrap_or(0)));
    for (i, e) in out.iter_mut().enumerate() {
        e.list_index = i as i64;
    }
    out
}

pub fn parse_flat_playlist(v: &Value, channel_id: &str) -> Vec<SourceEntry> {
    let mut out = vec![];
    let entries = v["entries"].as_array().cloned().unwrap_or_default();
    for (i, e) in entries.iter().enumerate() {
        let Some(id) = e["id"].as_str() else { continue };
        let live_status = e["live_status"].as_str().map(String::from);
        if matches!(live_status.as_deref(), Some("is_live") | Some("is_upcoming")) {
            continue; // belum selesai
        }
        out.push(SourceEntry {
            id: id.to_string(),
            channel_id: channel_id.to_string(),
            title: e["title"].as_str().unwrap_or("").to_string(),
            views: e["view_count"].as_i64(),
            likes: e["like_count"].as_i64(),
            ended_at: None,
            duration_s: seconds(&e["duration"]),
            live_status,
            has_transcript: None,
            verified: false,
            list_index: i as i64,
        });
    }
    out
}

pub fn parse_video_info(v: &Value, base: &SourceEntry) -> SourceEntry {
    let duration = seconds(&v["duration"]).or(base.duration_s);
    let start = ts(&v["release_timestamp"]).or_else(|| ts(&v["timestamp"]));
    let ended_at = match (start, duration) {
        (Some(s), Some(d)) => Some(s + chrono::Duration::seconds(d as i64)),
        (Some(s), None) => Some(s),
        _ => None,
    };
    let has_lang = |key: &str| {
        v[key]
            .as_object()
            .map(|m| m.keys().any(|k| k.starts_with("id") || k.starts_with("en") || k.ends_with("-orig")))
            .unwrap_or(false)
    };
    SourceEntry {
        id: base.id.clone(),
        // Video dari satu URL tidak punya kanal di pengaturan; namanya ikut di ID supaya tetap bisa disebut.
        channel_id: match v["channel"].as_str().or(v["uploader"].as_str()) {
            Some(n) if base.channel_id == URL_CHANNEL => format!("{URL_CHANNEL}{n}"),
            _ => base.channel_id.clone(),
        },
        title: v["title"].as_str().map(String::from).unwrap_or_else(|| base.title.clone()),
        views: v["view_count"].as_i64().or(base.views),
        likes: v["like_count"].as_i64().or(base.likes),
        ended_at,
        duration_s: duration,
        live_status: v["live_status"].as_str().map(String::from),
        has_transcript: Some(has_lang("subtitles") || has_lang("automatic_captions")),
        verified: true,
        list_index: base.list_index,
    }
}

/// Durasi dari yt-dlp. YouTube selalu memberi detik bulat; pecahan berarti "27.17" (27 menit 17 detik) yang salah terbaca.
fn seconds(v: &Value) -> Option<f64> {
    let d = v.as_f64()?;
    Some(if d.fract().abs() < 1e-9 { d } else { d.trunc() * 60.0 + (d.fract() * 100.0).round() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_every_youtube_link_shape() {
        for l in ["https://www.youtube.com/watch?v=8WVBT7FrgJI&list=x", "youtu.be/8WVBT7FrgJI?si=abc", "https://m.youtube.com/live/8WVBT7FrgJI", "https://youtube.com/shorts/8WVBT7FrgJI"] {
            assert_eq!(video_of(l), Some(("8WVBT7FrgJI".into(), None)), "{l}");
        }
        assert_eq!(video_of("https://youtu.be/8WVBT7FrgJI?t=1h2m3s").unwrap().1, Some(3723.0));
        assert_eq!(video_of("https://youtu.be/8WVBT7FrgJI?t=95").unwrap().1, Some(95.0));
        for l in ["", "https://www.youtube.com/@windahbasudara", "https://contoh.com/watch?v=8WVBT7FrgJI", "https://youtu.be/--exec"] {
            assert_eq!(video_of(l), None, "{l}");
        }
    }

    #[test]
    fn dotted_durations_are_minutes() {
        assert_eq!(seconds(&json!(3600)), Some(3600.0));
        assert_eq!(seconds(&json!(27.17)), Some(27.0 * 60.0 + 17.0));
        assert_eq!(seconds(&json!(null)), None);
    }

    #[test]
    fn topics_keep_only_finished_lives_about_them() {
        let ch = ChannelConfig { id: "topik:timnas-indonesia".into(), name: "Timnas Indonesia".into(), ..crate::config::default_channels()[0].clone() };
        let v = json!({"entries":[
            {"id":"a","title":"LIVE Timnas Indonesia vs Jepang","live_status":"was_live","timestamp":100},
            {"id":"b","title":"Cuplikan Timnas Indonesia","timestamp":300},
            {"id":"c","title":"Kumpul bareng warga","live_status":"was_live","timestamp":400},
            {"id":"d","title":"🔴 TIMNAS menang!","live_status":"was_live","timestamp":200},
            {"id":"e","title":"Timnas Indonesia sekarang","live_status":"is_live","timestamp":500}
        ]});
        let l = parse_topic(&v, &ch);
        assert_eq!(l.iter().map(|e| (e.id.as_str(), e.list_index)).collect::<Vec<_>>(), [("d", 0), ("a", 1)]);
    }

    #[test]
    fn parses_ytdlp_json() {
        let flat = json!({"entries":[
            {"id":"A","title":"Live A","view_count":1000,"live_status":"was_live"},
            {"id":"B","title":"Live now","live_status":"is_live"},
            {"id":"C","title":"Live C","view_count":5}
        ]});
        let es = parse_flat_playlist(&flat, "windah");
        assert_eq!(es.len(), 2);
        assert_eq!(es[1].list_index, 2);
        let info = json!({"title":"Live A","release_timestamp":1_700_000_000,"duration":3600,
            "like_count":50,"live_status":"was_live","automatic_captions":{"id":[{}]}});
        let v = parse_video_info(&info, &es[0]);
        assert_eq!(v.ended_at.unwrap().timestamp(), 1_700_003_600);
        assert_eq!(v.has_transcript, Some(true));
        assert_eq!(v.likes, Some(50));
    }

    /// Pencarian topik sungguhan: `OPENKLIP_UJI_YTDLP=… cargo test topic_search -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "butuh internet dan yt-dlp"]
    async fn topic_search_finds_finished_lives() {
        let ch = ChannelConfig { id: "topik:prabowo".into(), name: "Prabowo".into(), ..crate::config::default_channels()[0].clone() };
        let d = Discovery::YtDlp { program: std::env::var("OPENKLIP_UJI_YTDLP").unwrap_or_else(|_| "yt-dlp".into()) };
        let l = d.list_lives(&ch, 60).await.unwrap();
        println!("{} live", l.len());
        let v = d.verify(&l[0]).await.unwrap();
        println!("{} | selesai {:?} | subtitle {:?} | {:?}", v.title, v.ended_at, v.has_transcript, v.live_status);
        assert!(l.len() > 5 && v.is_finished_live() && v.channel_id == ch.id);
    }
}
