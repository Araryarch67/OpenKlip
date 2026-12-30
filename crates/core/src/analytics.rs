//! Umpan balik: metrik dibandingkan hanya pada platform dan umur unggahan yang sama.
//! Pola baru ditampilkan ketika sampelnya memadai.

use chrono::{DateTime, Timelike, Utc};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Umur unggahan (jam) saat metrik diambil.
pub const AGES_H: &[i64] = &[24, 72, 168];

#[derive(Debug, Clone, Default, Serialize)]
pub struct MetricSample {
    pub captured_at: DateTime<Utc>,
    pub views: Option<i64>,
    pub likes: Option<i64>,
    pub comments: Option<i64>,
    pub shares: Option<i64>,
    pub watch_time_s: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct MetricRow {
    pub publication_id: String,
    pub platform: String,
    pub channel_id: String,
    /// Gaya pembuka klipnya, lihat `learn::STYLES`.
    pub opening: String,
    pub published_at: DateTime<Utc>,
    pub sample: MetricSample,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pattern {
    pub platform: String,
    pub age_hours: i64,
    pub kind: String,
    pub label: String,
    pub samples: usize,
    pub median_views: i64,
    /// Rasio terhadap median platform pada umur yang sama.
    pub ratio: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub platform: String,
    pub age_hours: i64,
    pub samples: usize,
    pub enough: bool,
    pub median_views: Option<i64>,
    pub engagement_rate: Option<f64>,
    pub median_watch_s: Option<f64>,
}

/// Bucket umur terdekat yang sudah terlewati.
pub fn age_bucket(published: DateTime<Utc>, captured: DateTime<Utc>) -> Option<i64> {
    let h = (captured - published).num_hours();
    AGES_H.iter().rev().find(|a| h >= **a).copied()
}

/// Baca metrik dari jawaban `/analytics/posts/{id}`; nama kolom berbeda per platform.
pub fn parse_openpost(v: &Value) -> Option<MetricSample> {
    let it = v["items"].as_array()?.first()?;
    if it["metric_availability"].as_str() == Some("pending") {
        return None;
    }
    let m = &it["metrics"];
    let num = |keys: &[&str]| keys.iter().find_map(|k| m[*k].as_f64().or_else(|| m[*k]["value"].as_f64()));
    let s = MetricSample {
        captured_at: Utc::now(),
        views: num(&["views", "video_views", "plays"]).or_else(|| it["visibility"]["value"].as_f64()).map(|x| x as i64),
        likes: num(&["likes", "reactions"]).map(|x| x as i64),
        comments: num(&["comments", "replies"]).map(|x| x as i64),
        shares: num(&["shares", "reposts"]).map(|x| x as i64),
        watch_time_s: num(&["watch_time_seconds"]).or_else(|| num(&["watch_time_minutes", "estimatedMinutesWatched"]).map(|x| x * 60.0)),
    };
    (s.views.is_some() || s.likes.is_some()).then_some(s)
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

fn day_part(t: DateTime<Utc>) -> &'static str {
    match t.with_timezone(&chrono::Local).hour() {
        5..=10 => "Pagi (05–10)",
        11..=14 => "Siang (11–14)",
        15..=18 => "Sore (15–18)",
        _ => "Malam (19–04)",
    }
}

pub fn summarize(rows: &[MetricRow], min_sample: usize) -> (Vec<Summary>, Vec<Pattern>) {
    let mut groups: BTreeMap<(String, i64), Vec<&MetricRow>> = BTreeMap::new();
    for r in rows {
        if let Some(a) = age_bucket(r.published_at, r.sample.captured_at) {
            groups.entry((r.platform.clone(), a)).or_default().push(r);
        }
    }
    let views = |rs: &[&MetricRow]| median(rs.iter().filter_map(|r| r.sample.views.map(|v| v as f64)).collect());
    let mut sums = vec![];
    let mut pats = vec![];
    for ((platform, age), rs) in groups {
        let med = views(&rs);
        let eng = median(
            rs.iter()
                .filter_map(|r| {
                    let v = r.sample.views.filter(|v| *v > 0)? as f64;
                    let e = r.sample.likes.unwrap_or(0) + r.sample.comments.unwrap_or(0) + r.sample.shares.unwrap_or(0);
                    Some(e as f64 / v)
                })
                .collect(),
        );
        let enough = rs.len() >= min_sample;
        sums.push(Summary {
            platform: platform.clone(), age_hours: age, samples: rs.len(), enough,
            median_views: med.map(|m| m as i64), engagement_rate: eng,
            median_watch_s: median(rs.iter().filter_map(|r| r.sample.watch_time_s).collect()),
        });
        let Some(med) = med.filter(|m| enough && *m > 0.0) else { continue };
        for (kind, key) in [
            ("jam", (|r: &MetricRow| day_part(r.published_at).to_string()) as fn(&MetricRow) -> String),
            ("kanal", |r: &MetricRow| r.channel_id.trim_start_matches(crate::discovery::URL_CHANNEL).to_string()),
        ] {
            let mut sub: BTreeMap<String, Vec<&MetricRow>> = BTreeMap::new();
            for r in &rs {
                sub.entry(key(r)).or_default().push(r);
            }
            for (label, s) in sub.into_iter().filter(|(l, s)| s.len() >= min_sample && !l.is_empty()) {
                if let Some(m) = views(&s) {
                    pats.push(Pattern {
                        platform: platform.clone(), age_hours: age, kind: kind.into(), label,
                        samples: s.len(), median_views: m as i64, ratio: m / med,
                    });
                }
            }
        }
    }
    pats.sort_by(|a, b| b.ratio.total_cmp(&a.ratio));
    (sums, pats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn row(ch: &str, views: i64, age: i64) -> MetricRow {
        let p: DateTime<Utc> = "2026-12-01T12:00:00Z".parse().unwrap();
        MetricRow {
            opening: String::new(),
            publication_id: String::new(), platform: "youtube".into(), channel_id: ch.into(), published_at: p,
            sample: MetricSample { captured_at: p + Duration::hours(age), views: Some(views), likes: Some(views / 10), ..Default::default() },
        }
    }

    #[test]
    fn patterns_need_samples_and_same_age() {
        let mut rows: Vec<_> = (0..3).map(|i| row("windah", 1000 + i, 25)).collect();
        rows.push(row("windah", 999_999, 170));
        let (s, p) = summarize(&rows, 5);
        assert!(p.is_empty());
        assert_eq!(s.len(), 2);
        assert!(!s[0].enough);
        rows.extend((0..5).map(|i| row("deankt", 100 + i, 30)));
        rows.extend((0..3).map(|i| row("windah", 1100 + i, 26)));
        let (_, p) = summarize(&rows, 5);
        assert_eq!(p.iter().find(|x| x.kind == "kanal").unwrap().label, "windah");
    }
}
