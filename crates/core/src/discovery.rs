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
            Discovery::YtDlp { program } => {
                let mut c = proc::cmd(program);
                c.args(["--flat-playlist", "-J", "--no-warnings", "--playlist-end"])
                    .arg(limit.to_string())
                    .args(["--extractor-args", "youtubetab:approximate_date", "--extractor-args", "youtube:lang=id"])
                    .arg(&ch.url);
                let out = proc::run(c, Duration::from_secs(180), "yt-dlp daftar kanal").await?;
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
        channel_id: base.channel_id.clone(),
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
    fn dotted_durations_are_minutes() {
        assert_eq!(seconds(&json!(3600)), Some(3600.0));
        assert_eq!(seconds(&json!(27.17)), Some(27.0 * 60.0 + 17.0));
        assert_eq!(seconds(&json!(null)), None);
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
}
