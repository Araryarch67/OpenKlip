//! Progres menuju syarat monetisasi YouTube (tingkat pendapatan iklan), dihitung dari data yang dibuka YouTube.
//! Syaratnya: support.google.com/youtube/answer/72851, dibaca 31 Desember 2026.

use crate::db::Db;
use crate::direct::Hub;
use anyhow::{Context, Result};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const SUBSCRIBERS: i64 = 1_000;
pub const SHORTS_VIEWS: i64 = 10_000_000;
pub const WATCH_HOURS: i64 = 4_000;
const DAYS: i64 = 90;
const KEEP: usize = 120;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Day {
    pub date: NaiveDate,
    /// `None` = jumlahnya disembunyikan pemilik channel.
    pub subscribers: Option<i64>,
    /// Views Shorts publik yang terbit dalam 90 hari terakhir. Perkiraan: YouTube hanya menghitung penonton dari feed Shorts.
    pub shorts_views: i64,
    pub shorts: usize,
    pub long: usize,
}

fn key(account: &str) -> String {
    format!("target:{account}")
}

pub fn history(db: &Db, account: &str) -> Vec<Day> {
    db.get_state(&key(account)).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// `PT1M30S` → 90.
fn seconds(d: &str) -> i64 {
    let (mut out, mut n) = (0, 0);
    for c in d.chars() {
        match c {
            '0'..='9' => n = n * 10 + c.to_digit(10).unwrap() as i64,
            'D' => (out, n) = (out + n * 86400, 0),
            'H' => (out, n) = (out + n * 3600, 0),
            'M' => (out, n) = (out + n * 60, 0),
            'S' => (out, n) = (out + n, 0),
            _ => n = 0,
        }
    }
    out
}

fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok())
}

fn tally(day: &mut Day, videos: &Value) {
    for v in videos["items"].as_array().into_iter().flatten().filter(|v| v["status"]["privacyStatus"] == "public") {
        if seconds(v["contentDetails"]["duration"].as_str().unwrap_or("")) <= 180 {
            day.shorts += 1;
            day.shorts_views += number(&v["statistics"]["viewCount"]).unwrap_or(0);
        } else {
            day.long += 1;
        }
    }
}

/// Ambil angka hari ini untuk satu akun YouTube. Paling banyak 500 video, sekitar 20 unit dari kuota harian.
pub async fn measure(hub: &Hub, account: &str) -> Result<Day> {
    let c = hub.youtube(account, "channels?part=statistics,contentDetails&mine=true").await?;
    let c = c["items"].get(0).context("channel YouTube tidak ditemukan")?;
    let mut day = Day { date: Utc::now().date_naive(), subscribers: number(&c["statistics"]["subscriberCount"]).filter(|_| c["statistics"]["hiddenSubscriberCount"] != true), ..Default::default() };
    let list = c["contentDetails"]["relatedPlaylists"]["uploads"].as_str().unwrap_or("").to_string();
    let mut page = String::new();
    for _ in 0..10 {
        if list.is_empty() {
            break;
        }
        let v = hub.youtube(account, &format!("playlistItems?part=contentDetails&maxResults=50&playlistId={list}{page}")).await?;
        let items: Vec<&Value> = v["items"].as_array().into_iter().flatten().collect();
        let fresh: Vec<&str> = items.iter().map(|i| &i["contentDetails"])
            .filter(|c| c["videoPublishedAt"].as_str().and_then(|t| t.parse::<DateTime<Utc>>().ok()).is_some_and(|t| Utc::now() - t < Duration::days(DAYS)))
            .filter_map(|c| c["videoId"].as_str()).collect();
        if !fresh.is_empty() {
            tally(&mut day, &hub.youtube(account, &format!("videos?part=statistics,status,contentDetails&maxResults=50&id={}", fresh.join(","))).await?);
        }
        match v["nextPageToken"].as_str() {
            Some(t) if !fresh.is_empty() => page = format!("&pageToken={t}"),
            _ => break,
        }
    }
    Ok(day)
}

pub fn due(db: &Db, account: &str) -> bool {
    history(db, account).last().is_none_or(|d| d.date != Utc::now().date_naive())
}

pub fn save(db: &Db, account: &str, day: Day) -> Result<()> {
    let mut l = history(db, account);
    l.retain(|d| d.date != day.date);
    l.push(day);
    l.drain(..l.len().saturating_sub(KEEP));
    db.set_state(&key(account), &serde_json::to_string(&l)?)
}

/// Channel dengan angka terbarunya, dan angka sekitar seminggu sebelumnya bila ada.
fn channels(db: &Db) -> Vec<(String, Day, Option<Day>)> {
    db.accounts().unwrap_or_default().into_iter().filter(|a| a.platform == "youtube" && a.active).filter_map(|a| {
        let l = history(db, &a.id);
        let now = l.last()?.clone();
        let old = l.iter().rev().find(|d| now.date - d.date >= Duration::days(7)).cloned();
        Some((a.name, now, old))
    }).collect()
}

/// Untuk layar.
pub fn report(db: &Db) -> Value {
    json!({"subscribers":SUBSCRIBERS,"shorts_views":SHORTS_VIEWS,"watch_hours":WATCH_HOURS,"channels":channels(db).into_iter().map(|(name, d, old)| json!({
        "name":name,"now":d,"week":old.map(|o| json!({"subscribers":d.subscribers.zip(o.subscribers).map(|(a, b)| a - b),"shorts_views":d.shorts_views - o.shorts_views}))})).collect::<Vec<_>>()})
}

/// Untuk evaluasi harian.
pub fn lines(db: &Db) -> Vec<String> {
    channels(db).into_iter().map(|(name, d, old)| {
        let subs = d.subscribers.map_or("tidak diketahui".into(), |n| n.to_string());
        let week = old.map(|o| format!(", seminggu sebelumnya {} subscriber dan {} views", o.subscribers.map_or("?".into(), |n| n.to_string()), o.shorts_views)).unwrap_or_default();
        format!("{name}: {subs} dari {SUBSCRIBERS} subscriber, sekitar {} dari {SHORTS_VIEWS} views Shorts dalam {DAYS} hari dari {} Shorts{week}", d.shorts_views, d.shorts)
    }).collect()
}

/// Untuk saran.md.
pub fn advice(db: &Db) -> Vec<String> {
    let mut l = vec![
        format!("Tujuan channel: lolos monetisasi YouTube, yaitu 1.000 subscriber ditambah 10 juta views Shorts dalam {DAYS} hari atau 4.000 jam tonton video panjang dalam setahun."),
        "YouTube menolak monetisasi untuk klip orang lain yang hanya dipotong, walau pemiliknya mengizinkan. Pilih momen yang bisa dijadikan cerita utuh, dan tulis hook, judul, serta deskripsi yang menambah konteks atau sudut pandang sendiri, bukan sekadar menyalin judul live.".into(),
    ];
    l.extend(lines(db));
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_public_shorts_only() {
        assert_eq!((seconds("PT1M30S"), seconds("PT3M"), seconds("PT1H2S"), seconds("P1DT1S")), (90, 180, 3602, 86401));
        let v = |len: &str, p: &str, n: &str| json!({"status":{"privacyStatus":p},"contentDetails":{"duration":len},"statistics":{"viewCount":n}});
        let mut d = Day::default();
        tally(&mut d, &json!({"items":[v("PT50S", "public", "1200"), v("PT3M", "public", "30"), v("PT50S", "private", "999"), v("PT12M", "public", "500")]}));
        assert_eq!((d.shorts, d.shorts_views, d.long), (2, 1230, 1));
    }

    #[test]
    fn progress_compares_with_last_week() {
        let db = Db::open_in_memory().unwrap();
        db.save_account(&crate::db::AccountRow { id: "yt:A".into(), platform: "youtube".into(), name: "Klipku".into(), active: true, error: None, followers: None }).unwrap();
        assert!(due(&db, "yt:A") && lines(&db).is_empty());
        let today = Utc::now().date_naive();
        for (ago, subs, views) in [(8, 10, 100), (3, 15, 700), (0, 25, 2000)] {
            save(&db, "yt:A", Day { date: today - Duration::days(ago), subscribers: Some(subs), shorts_views: views, shorts: 3, long: 0 }).unwrap();
        }
        assert!(!due(&db, "yt:A"));
        let c = &report(&db)["channels"][0];
        assert_eq!((c["week"]["subscribers"].as_i64(), c["week"]["shorts_views"].as_i64()), (Some(15), Some(1900)));
        assert!(lines(&db)[0].contains("25 dari 1000 subscriber"));
    }
}
