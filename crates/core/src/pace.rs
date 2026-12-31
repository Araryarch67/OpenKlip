//! Jarak posting: paling banyak beberapa video per jam dan per hari di tiap akun, ditambah putaran rehat.
//! Platform tidak mengumumkan angka amannya; ini penjagaan supaya akun tidak terlihat seperti spam.

use crate::config::Settings;
use crate::db::{Db, PublicationRow};
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use rusqlite::params;

const REST: &str = "rehat_sampai";
const ROUND: &str = "putaran_normal";

/// Kapan video ini boleh mulai dikirim; `None` bila boleh sekarang.
fn hold(db: &Db, s: &Settings, p: &PublicationRow, now: DateTime<Utc>) -> Result<Option<(DateTime<Utc>, String)>> {
    let busy: i64 = db.conn.query_row("SELECT COUNT(*) FROM clips WHERE id=?1 AND status IN ('waiting_ai','rendering')", [p.clip_id], |r| r.get(0))?;
    if busy > 0 {
        return Ok(Some((now + Duration::minutes(5), "Klipnya sedang dikerjakan ulang oleh AI".into())));
    }
    // Yang sudah mulai dikirim diselesaikan, tidak ditahan di tengah jalan.
    if p.submitted_at.is_some() || p.request_id.is_some() {
        return Ok(None);
    }
    if !p.by_user && let Some(t) = rest_until(db).filter(|t| *t > now) {
        return Ok(Some((t, "Menunggu putaran riset selesai".into())));
    }
    let mut q = db.conn.prepare("SELECT COALESCE(submitted_at,confirmed_at) AS t FROM publications WHERE account=?1 AND id<>?2 AND status<>'failed' AND t IS NOT NULL")?;
    let mut sent: Vec<DateTime<Utc>> = q.query_map(params![p.account, p.id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    sent.sort_by(|a, b| b.cmp(a));
    let full = |max: u32, span: Duration, name: &str| {
        let at = sent.get((max as usize).checked_sub(1)?)?;
        (*at + span > now).then(|| (*at + span, format!("Menunggu giliran: paling banyak {max} video per {name}")))
    };
    // Yang diminta pengguna sendiri tidak ikut menunggu jam ramai.
    let hour = if p.by_user { None } else { crate::hours::wait(db, s, &p.platform, &sent, now)? };
    Ok(full(s.posts_per_hour, Duration::hours(1), "jam").into_iter().chain(full(s.posts_per_day, Duration::hours(24), "hari")).chain(hour).max_by_key(|x| x.0))
}

/// Tahan publikasi yang melewati batas; mengembalikan `true` bila ditahan.
pub fn held(db: &Db, s: &Settings, p: &PublicationRow) -> Result<bool> {
    let Some((t, why)) = hold(db, s, p, Utc::now())? else { return Ok(false) };
    db.conn.execute("UPDATE publications SET retry_at=?2,last_error=?3 WHERE id=?1", params![p.id, t, why])?;
    Ok(true)
}

pub fn rest_until(db: &Db) -> Option<DateTime<Utc>> {
    db.get_state(REST).ok().flatten().and_then(|t| t.parse().ok())
}

/// Yang dikerjakan putaran otomatis berikutnya, beserta alasannya.
#[derive(Debug, PartialEq)]
pub enum Turn {
    Clip,
    Research(String),
    /// Antrean posting sudah cukup banyak: tidak membuat apa-apa dulu, posting tetap jalan.
    Wait(String),
}

/// Sudah waktunya putaran riset, jadi putaran klip baru menunggu yang masih berjalan selesai dulu.
pub fn study_next(db: &Db, s: &Settings, study: bool) -> bool {
    study && s.rest_every > 0 && s.seo_research_enabled && db.get_state(ROUND).ok().flatten().and_then(|x| x.parse::<u32>().ok()).unwrap_or(0) >= s.rest_every
}

/// Tentukan giliran putaran ini. `study` = memang ada channel yang risetnya sudah waktunya diperbarui.
/// Riset tidak pernah dua kali berturut-turut, supaya klip tetap dibuat.
pub fn turn(db: &Db, s: &Settings, next: DateTime<Utc>, study: bool) -> Result<Turn> {
    let n: u32 = db.get_state(ROUND)?.and_then(|x| x.parse().ok()).unwrap_or(0);
    let waiting: u32 = if s.posts_per_hour == 0 || !s.publishing_enabled { 0 } else {
        db.conn.query_row("SELECT COUNT(DISTINCT p.clip_id) FROM publications p JOIN clips c ON c.id=p.clip_id WHERE c.kind='auto' AND p.status='queued' AND p.submitted_at IS NULL", [], |r| r.get(0))?
    };
    let research = s.rest_every > 0 && s.seo_research_enabled && study && n > 0;
    let stock = (s.posts_per_hour * 3).max(4);
    if waiting >= stock {
        return Ok(Turn::Wait(format!("{waiting} klip masih mengantre posting, jadi belum perlu membuat klip baru")));
    }
    if research && n >= s.rest_every {
        db.set_state(ROUND, "0")?;
        // Posting ikut rehat hanya di giliran riset biasa. Saat antrean menumpuk posting justru harus jalan terus.
        if waiting == 0 {
            db.set_state(REST, &next.to_rfc3339())?;
        }
        return Ok(Turn::Research(format!("{n} putaran sebelumnya membuat klip, jadi putaran ini dipakai untuk riset")));
    }
    if research && waiting > 0 && waiting >= s.posts_per_hour {
        db.set_state(ROUND, "0")?;
        return Ok(Turn::Research(format!("{waiting} klip masih mengantre posting, jadi putaran ini dipakai untuk riset. Postingnya tetap jalan")));
    }
    db.set_state(ROUND, &(n + 1).to_string())?;
    Ok(Turn::Clip)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Db, Settings, DateTime<Utc>) {
        (Db::open_in_memory().unwrap(), Settings { posts_per_hour: 2, posts_per_day: 3, rest_every: 2, best_hours: false, seo_research_enabled: true, publishing_enabled: true, ..Default::default() }, Utc::now())
    }

    fn publication(db: &Db, account: &str, sent: Option<DateTime<Utc>>) -> PublicationRow {
        db.conn.execute("INSERT INTO clips(kind,status,plan_json,created_at,updated_at) VALUES('auto','queued','{}','x','x')", []).unwrap();
        let c = db.conn.last_insert_rowid();
        let id = db.ensure_publication(c, "youtube", account).unwrap();
        if let Some(t) = sent {
            db.conn.execute("UPDATE publications SET submitted_at=?2,status='published' WHERE id=?1", params![id, t]).unwrap();
        }
        db.publication(&id).unwrap().unwrap()
    }

    #[test]
    fn waits_for_the_hourly_and_daily_turn() {
        let (db, s, now) = setup();
        let ago = |m| Some(now - Duration::minutes(m));
        let new = publication(&db, "yt:1", None);
        assert!(hold(&db, &s, &new, now).unwrap().is_none());
        publication(&db, "yt:1", ago(50));
        assert!(hold(&db, &s, &new, now).unwrap().is_none());
        publication(&db, "yt:1", ago(10));
        // Slot kosong saat unggahan 50 menit lalu genap satu jam.
        assert_eq!(hold(&db, &s, &new, now).unwrap().unwrap().0, now + Duration::minutes(10));
        // Akun lain punya jatahnya sendiri.
        assert!(hold(&db, &s, &publication(&db, "yt:2", None), now).unwrap().is_none());
        publication(&db, "yt:1", ago(600));
        assert_eq!(hold(&db, &s, &new, now).unwrap().unwrap().0, now + Duration::minutes(1440 - 600));
        assert!(hold(&db, &Settings { posts_per_hour: 0, posts_per_day: 0, ..s.clone() }, &new, now).unwrap().is_none());
        assert!(held(&db, &s, &new).unwrap());
        assert!(db.publication(&new.id).unwrap().unwrap().retry_at.is_some());
    }

    #[test]
    fn every_third_round_is_for_research() {
        let (db, s, now) = setup();
        let next = now + Duration::minutes(15);
        let is = |t: Turn| matches!(t, Turn::Research(_));
        let r: Vec<bool> = (0..6).map(|_| is(turn(&db, &s, next, true).unwrap())).collect();
        assert_eq!(r, [false, false, true, false, false, true]);
        // Selama rehat hanya yang diminta pengguna sendiri yang dikirim.
        let mut p = publication(&db, "yt:1", None);
        assert_eq!(hold(&db, &s, &p, now).unwrap().unwrap().0, next);
        p.by_user = true;
        assert!(hold(&db, &s, &p, now).unwrap().is_none());
        // Dimatikan, atau semua risetnya masih baru: selalu membuat klip.
        for _ in 0..5 {
            assert_eq!(turn(&db, &Settings { rest_every: 0, ..s.clone() }, next, true).unwrap(), Turn::Clip);
            assert_eq!(turn(&db, &s, next, false).unwrap(), Turn::Clip);
        }
    }

    #[test]
    fn a_queue_never_locks_itself() {
        let (db, s, now) = setup();
        let old = publication(&db, "yt:1", None);
        publication(&db, "yt:1", None);
        let next = now + Duration::minutes(15);
        let l: Vec<Turn> = (0..8).map(|_| turn(&db, &s, next, true).unwrap()).collect();
        assert!(l.windows(2).all(|w| !matches!((&w[0], &w[1]), (Turn::Research(_), Turn::Research(_)))), "{l:?}");
        assert!(l.iter().filter(|t| **t == Turn::Clip).count() >= 4);
        // Riset karena antrean tidak boleh menahan antrean itu sendiri.
        assert!(hold(&db, &s, &old, now).unwrap().is_none());
        for _ in 0..5 {
            publication(&db, "yt:1", None);
        }
        assert!(matches!(turn(&db, &s, next, true).unwrap(), Turn::Wait(_)));
        assert!(hold(&db, &s, &old, now).unwrap().is_none());
    }
}
