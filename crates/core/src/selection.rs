//! Pemilihan kandidat: verifikasi awal, kandidat terbaru (72 jam), arsip dengan rotasi kanal,
//! dan pencegahan duplikat. Semua fungsi di sini murni agar mudah dicocokkan dengan data uji EtaKlip.

use crate::config::{ChannelConfig, ChannelRule};
use crate::db::{UsageRecord, normalize_title};
use crate::model::{Pool, SourceEntry};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub entry: SourceEntry,
    pub pool: Pool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Skipped {
    pub entry: SourceEntry,
    pub reason: String,
}

/// Dua entri terbaru dan dua dengan tayangan tertinggi yang belum ditangani.
pub fn verification_targets(entries: &[SourceEntry], usage: &[UsageRecord]) -> Vec<String> {
    let used: HashSet<&str> = usage.iter().map(|u| u.source_id.as_str()).collect();
    let open: Vec<&SourceEntry> = entries.iter().filter(|e| !used.contains(e.id.as_str())).collect();

    let mut newest = open.clone();
    newest.sort_by_key(|e| e.list_index);
    let mut out: Vec<String> = newest.iter().take(2).map(|e| e.id.clone()).collect();

    let mut popular = open.clone();
    popular.sort_by(|a, b| b.views.unwrap_or(-1).cmp(&a.views.unwrap_or(-1)).then(a.list_index.cmp(&b.list_index)));
    for e in popular {
        if out.len() >= 4 {
            break;
        }
        if !out.contains(&e.id) {
            out.push(e.id.clone());
        }
    }
    out
}

/// Alasan duplikat: ID sumber sudah dipakai, atau judul identik dari kanal sama dalam selang waktu.
pub fn duplicate_reason(e: &SourceEntry, usage: &[UsageRecord], window_hours: i64) -> Option<String> {
    if usage.iter().any(|u| u.source_id == e.id) {
        return Some("ID sumber sudah pernah dipakai".into());
    }
    let norm = normalize_title(&e.title);
    let ended = e.ended_at?;
    let window = Duration::hours(window_hours);
    // Satu acara sering disiarkan banyak channel dengan judul yang sedikit berbeda.
    if e.channel_id.starts_with(crate::config::TOPIC) {
        let a: HashSet<&str> = norm.split(' ').collect();
        let same = |t: &str| {
            let b: HashSet<&str> = t.split(' ').collect();
            a.intersection(&b).count() * 10 >= a.union(&b).count() * 6
        };
        if usage.iter().any(|u| u.channel_id == e.channel_id && same(&u.title_norm) && u.ended_at.is_some_and(|t| (t - ended).abs() <= window)) {
            return Some("Acara yang sama sudah pernah dijadikan klip".into());
        }
    }
    for u in usage.iter().filter(|u| u.channel_id == e.channel_id && u.title_norm == norm) {
        if let Some(ue) = u.ended_at
            && (ue - ended).abs() <= window
        {
            return Some(format!(
                "Judul identik dengan sumber {} (selisih {} menit)",
                u.source_id,
                (ue - ended).num_minutes().abs()
            ));
        }
    }
    None
}

const COC_ATTACK_WORDS: &[&str] = &[
    "serang", "serangan", "attack", "bintang", "star", "strategi", "strategy", "tutorial", "cara", "war",
    "cwl", "legend", "base", "army", "pasukan",
];

/// Aturan kanal berbasis judul (pemeriksaan awal; isi cerita diperiksa lagi di perencana).
pub fn rule_reason(e: &SourceEntry, ch: &ChannelConfig) -> Option<String> {
    match ch.rule {
        ChannelRule::General => None,
        ChannelRule::CocAttackTutorial => {
            let t = normalize_title(&e.title);
            let words: Vec<&str> = t.split(' ').collect();
            let hit = COC_ATTACK_WORDS.iter().any(|w| words.iter().any(|x| x.starts_with(w)))
                || t.contains("3 bintang")
                || t.contains("th1");
            if hit { None } else { Some("Bukan tutorial serangan Clash of Clans".into()) }
        }
    }
}

fn base_skip_reason(e: &SourceEntry, ch: &ChannelConfig, usage: &[UsageRecord], dup_hours: i64) -> Option<String> {
    if !e.is_finished_live() {
        return Some(format!("Bukan live yang sudah selesai ({})", e.live_status.as_deref().unwrap_or("?")));
    }
    if e.verified && e.has_transcript == Some(false) {
        return Some("Transkrip tidak tersedia".into());
    }
    duplicate_reason(e, usage, dup_hours).or_else(|| rule_reason(e, ch))
}

pub struct SelectionContext<'a> {
    pub now: DateTime<Utc>,
    pub channels: &'a [ChannelConfig],
    pub entries: &'a HashMap<String, Vec<SourceEntry>>,
    pub usage: &'a [UsageRecord],
    pub turns: &'a HashMap<String, Option<DateTime<Utc>>>,
    pub recent_window_hours: i64,
    pub duplicate_title_window_hours: i64,
}

impl SelectionContext<'_> {
    fn enabled_channels(&self) -> impl Iterator<Item = &ChannelConfig> {
        self.channels.iter().filter(|c| c.enabled)
    }

    /// Kandidat terbaru: terverifikasi, selesai dalam jendela waktu, diurutkan berdasarkan waktu selesai terbaru.
    pub fn recent(&self) -> (Vec<Candidate>, Vec<Skipped>) {
        let cutoff = self.now - Duration::hours(self.recent_window_hours);
        let mut cands = vec![];
        let mut skipped = vec![];
        for ch in self.enabled_channels() {
            for e in self.entries.get(&ch.id).into_iter().flatten() {
                let Some(ended) = e.ended_at else { continue };
                if !e.verified || ended < cutoff {
                    continue;
                }
                match base_skip_reason(e, ch, self.usage, self.duplicate_title_window_hours) {
                    Some(r) => skipped.push(Skipped { entry: e.clone(), reason: r }),
                    None => {
                        let age_h = (self.now - ended).num_minutes() as f64 / 60.0;
                        cands.push(Candidate {
                            entry: e.clone(),
                            pool: Pool::Recent,
                            reason: format!("Live selesai {:.1} jam lalu", age_h),
                        })
                    }
                }
            }
        }
        cands.sort_by(|a, b| b.entry.ended_at.cmp(&a.entry.ended_at).then(a.entry.id.cmp(&b.entry.id)));
        (cands, skipped)
    }

    /// Urutan kanal arsip: yang paling lama belum mendapat giliran lebih dulu (belum pernah = paling awal).
    pub fn archive_channel_order(&self) -> Vec<&ChannelConfig> {
        let mut chans: Vec<(usize, &ChannelConfig)> = self.enabled_channels().enumerate().collect();
        chans.sort_by(|(ia, a), (ib, b)| {
            let ta = self.turns.get(&a.id).cloned().flatten();
            let tb = self.turns.get(&b.id).cloned().flatten();
            match (ta, tb) {
                (None, None) => ia.cmp(ib),
                (None, Some(_)) => Ordering::Less,
                (Some(_), None) => Ordering::Greater,
                (Some(x), Some(y)) => x.cmp(&y).then(ia.cmp(ib)),
            }
        });
        chans.into_iter().map(|(_, c)| c).collect()
    }

    /// Kandidat arsip. Dalam kanal: tayangan, like (bila ada), lalu waktu selesai.
    pub fn archive(&self, exclude: &HashSet<String>) -> (Vec<Candidate>, Vec<Skipped>) {
        let mut cands = vec![];
        let mut skipped = vec![];
        for (turn_rank, ch) in self.archive_channel_order().into_iter().enumerate() {
            let mut list: Vec<&SourceEntry> = self
                .entries
                .get(&ch.id)
                .into_iter()
                .flatten()
                .filter(|e| !exclude.contains(&e.id))
                .collect();
            list.sort_by(|a, b| archive_cmp(a, b));
            for e in list {
                match base_skip_reason(e, ch, self.usage, self.duplicate_title_window_hours) {
                    Some(r) => skipped.push(Skipped { entry: e.clone(), reason: r }),
                    None => cands.push(Candidate {
                        entry: e.clone(),
                        pool: Pool::Archive,
                        reason: format!(
                            "Arsip terpopuler {} (giliran channel #{}, {} tayangan)",
                            ch.name,
                            turn_rank + 1,
                            e.views.map(|v| v.to_string()).unwrap_or_else(|| "?".into())
                        ),
                    }),
                }
            }
        }
        (cands, skipped)
    }
}

pub fn archive_cmp(a: &SourceEntry, b: &SourceEntry) -> Ordering {
    b.views
        .unwrap_or(-1)
        .cmp(&a.views.unwrap_or(-1))
        .then(b.likes.unwrap_or(-1).cmp(&a.likes.unwrap_or(-1)))
        .then(b.ended_at.cmp(&a.ended_at))
        .then(a.id.cmp(&b.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_channels;

    fn entry(id: &str, ch: &str, title: &str, views: i64, ended_h_ago: Option<i64>, idx: i64) -> SourceEntry {
        let now = fixed_now();
        SourceEntry {
            id: id.into(),
            channel_id: ch.into(),
            title: title.into(),
            views: Some(views),
            likes: None,
            ended_at: ended_h_ago.map(|h| now - Duration::hours(h)),
            duration_s: Some(7200.0),
            live_status: Some("was_live".into()),
            has_transcript: Some(true),
            verified: ended_h_ago.is_some(),
            list_index: idx,
        }
    }

    fn fixed_now() -> DateTime<Utc> {
        "2026-12-29T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn verification_picks_two_newest_two_popular() {
        let es = vec![
            entry("a", "windah", "A", 10, None, 0),
            entry("b", "windah", "B", 50, None, 1),
            entry("c", "windah", "C", 900, None, 2),
            entry("d", "windah", "D", 700, None, 3),
            entry("e", "windah", "E", 800, None, 4),
        ];
        let usage = vec![UsageRecord { source_id: "c".into(), channel_id: "windah".into(), title_norm: "c".into(), ended_at: None }];
        assert_eq!(verification_targets(&es, &usage), vec!["a", "b", "e", "d"]);
    }

    #[test]
    fn recent_sorted_by_end_time_and_window() {
        let chans = default_channels();
        let mut m = HashMap::new();
        m.insert("windah".to_string(), vec![entry("w1", "windah", "Live 1", 5, Some(10), 0), entry("w2", "windah", "Live 2", 5, Some(80), 1)]);
        m.insert("deankt".to_string(), vec![entry("d1", "deankt", "Live D", 5, Some(2), 0)]);
        let usage = vec![];
        let turns = HashMap::new();
        let ctx = SelectionContext {
            now: fixed_now(), channels: &chans, entries: &m, usage: &usage, turns: &turns,
            recent_window_hours: 72, duplicate_title_window_hours: 6,
        };
        let (c, _) = ctx.recent();
        let ids: Vec<_> = c.iter().map(|c| c.entry.id.as_str()).collect();
        assert_eq!(ids, vec!["d1", "w1"]);
    }

    #[test]
    fn duplicate_title_within_six_hours() {
        let e = entry("new", "windah", "MABAR Horor!!", 1, Some(10), 0);
        let usage = vec![UsageRecord {
            source_id: "old".into(), channel_id: "windah".into(), title_norm: normalize_title("mabar horor"),
            ended_at: Some(fixed_now() - Duration::hours(14)),
        }];
        assert!(duplicate_reason(&e, &usage, 6).is_some());
        let usage_far = vec![UsageRecord { ended_at: Some(fixed_now() - Duration::hours(20)), ..usage[0].clone() }];
        assert!(duplicate_reason(&e, &usage_far, 6).is_none());
        let other_chan = vec![UsageRecord { channel_id: "deankt".into(), ..usage[0].clone() }];
        assert!(duplicate_reason(&e, &other_chan, 6).is_none());
    }

    #[test]
    fn archive_rotation_and_ordering() {
        let chans = default_channels();
        let mut m = HashMap::new();
        m.insert("windah".to_string(), vec![entry("w1", "windah", "x", 100, None, 0)]);
        let mut d1 = entry("d1", "deankt", "y", 500, None, 0);
        d1.likes = Some(10);
        let mut d2 = entry("d2", "deankt", "z", 500, None, 1);
        d2.likes = Some(20);
        m.insert("deankt".to_string(), vec![d1, d2, entry("d3", "deankt", "q", 900, None, 2)]);
        let mut turns = HashMap::new();
        turns.insert("windah".to_string(), Some(fixed_now()));
        turns.insert("deankt".to_string(), Some(fixed_now() - Duration::days(2)));
        for c in ["ishowspeed", "luthfi", "ciduk", "rinee"] {
            turns.insert(c.to_string(), Some(fixed_now() - Duration::hours(1)));
        }
        let usage = vec![];
        let ctx = SelectionContext {
            now: fixed_now(), channels: &chans, entries: &m, usage: &usage, turns: &turns,
            recent_window_hours: 72, duplicate_title_window_hours: 6,
        };
        let (c, _) = ctx.archive(&HashSet::new());
        let ids: Vec<_> = c.iter().map(|c| c.entry.id.as_str()).collect();
        assert_eq!(ids, vec!["d3", "d2", "d1", "w1"]);
    }

    #[test]
    fn ciduk_requires_attack_tutorial() {
        let chans = default_channels();
        let ciduk = chans.iter().find(|c| c.id == "ciduk").unwrap();
        assert!(rule_reason(&entry("1", "ciduk", "Cara serang TH16 3 bintang", 1, None, 0), ciduk).is_none());
        assert!(rule_reason(&entry("2", "ciduk", "Ngobrol santai malam minggu", 1, None, 0), ciduk).is_some());
    }
}
