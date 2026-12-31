//! Jam upload: views klip sendiri dibandingkan menurut jam terbitnya, pada platform dan umur video yang sama.
//! Hasilnya dipakai antrean posting dan saran jadwal. Selama datanya sedikit, jamnya disebar supaya bisa dibandingkan.

use crate::analytics::age_bucket;
use crate::config::Settings;
use crate::db::Db;
use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, Local, Timelike, Utc};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Lebar satu jendela. Per jam terlalu sedikit contohnya.
const WIDE: u32 = 3;
const WINDOWS: usize = 24 / WIDE as usize;
/// Contoh minimal per jendela sebelum angkanya dipercaya.
const OWN: usize = 3;
/// Jendela yang sudah cukup contohnya sebelum bisa disebut lebih ramai dari yang lain.
const COMPARED: usize = 3;
/// Kebiasaan penonton berubah, jadi data lama tidak dipakai. Jam yang dihindari pun akhirnya dicoba lagi.
const RECENT_D: i64 = 60;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Window {
    pub videos: usize,
    /// Views dibanding biasanya; ditarik mendekati 1 selama contohnya sedikit.
    pub ratio: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Hours {
    pub windows: Vec<Window>,
    /// (hari kerja, akhir pekan)
    pub days: [Window; 2],
}

pub fn label(w: usize) -> String {
    let a = w as u32 * WIDE;
    format!("{a:02}.00–{:02}.00", (a + WIDE) % 24)
}

fn window(t: DateTime<Utc>) -> usize {
    (t.with_timezone(&Local).hour() / WIDE) as usize
}

fn median(mut v: Vec<i64>) -> i64 {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

/// Rata-rata geometris, supaya satu video viral tidak menentukan jamnya sendirian.
fn blend(l: &[f64]) -> Window {
    Window { videos: l.len(), ratio: (l.iter().sum::<f64>() / (l.len() as f64 + 2.0)).exp() }
}

pub fn study(db: &Db, platform: &str, now: DateTime<Utc>) -> Result<Hours> {
    let mut last: BTreeMap<String, crate::analytics::MetricRow> = BTreeMap::new();
    for m in db.metric_rows()?.into_iter().filter(|m| m.platform == platform && m.sample.views.is_some() && now - m.published_at < Duration::days(RECENT_D)) {
        if last.get(&m.publication_id).is_none_or(|x| m.sample.captured_at > x.sample.captured_at) {
            last.insert(m.publication_id.clone(), m);
        }
    }
    let mut ages: BTreeMap<i64, Vec<(DateTime<Utc>, i64)>> = BTreeMap::new();
    for (id, m) in &last {
        if let Some(a) = age_bucket(m.published_at, m.sample.captured_at)
            && !crate::saran::hidden(db, id)
        {
            ages.entry(a).or_default().push((m.published_at, m.sample.views.unwrap_or(0)));
        }
    }
    let (mut by, mut days) = (vec![vec![]; WINDOWS], [vec![], vec![]]);
    for l in ages.values().filter(|l| l.len() >= OWN) {
        let usual = median(l.iter().map(|x| x.1).collect());
        for (t, v) in l {
            let r = ((*v + 1) as f64 / (usual + 1) as f64).ln().clamp(-2.0, 2.0);
            by[window(*t)].push(r);
            days[(t.with_timezone(&Local).weekday().num_days_from_monday() >= 5) as usize].push(r);
        }
    }
    Ok(Hours { windows: by.iter().map(|l| blend(l)).collect(), days: [blend(&days[0]), blend(&days[1])] })
}

impl Hours {
    pub fn ready(&self) -> bool {
        self.windows.iter().filter(|w| w.videos >= OWN).count() >= COMPARED
    }

    /// Jendela yang terbukti lebih ramai, paling ramai dulu.
    pub fn best(&self) -> Vec<usize> {
        if !self.ready() {
            return vec![];
        }
        let mut l: Vec<usize> = (0..self.windows.len()).filter(|i| self.windows[*i].videos >= OWN && self.windows[*i].ratio >= 1.15).collect();
        l.sort_by(|a, b| self.windows[*b].ratio.total_cmp(&self.windows[*a].ratio));
        l.truncate(3);
        l
    }

    fn quiet(&self, w: usize) -> bool {
        self.ready() && self.windows[w].videos >= OWN && self.windows[w].ratio <= 0.75
    }
}

/// Awal jendela berikutnya yang memenuhi `f`.
fn next(now: DateTime<Utc>, f: impl Fn(usize) -> bool) -> Option<DateTime<Utc>> {
    let l = now.with_timezone(&Local);
    let start = now - Duration::seconds((l.hour() % WIDE * 3600 + l.minute() * 60 + l.second()) as i64);
    (1..=WINDOWS as i64).map(|i| start + Duration::hours(i * WIDE as i64)).find(|t| f(window(*t)))
}

/// Tahan klip otomatis sampai jam yang lebih baik. `sent` = waktu kirim sebelumnya di akun yang sama.
pub fn wait(db: &Db, s: &Settings, platform: &str, sent: &[DateTime<Utc>], now: DateTime<Utc>) -> Result<Option<(DateTime<Utc>, String)>> {
    if !s.best_hours {
        return Ok(None);
    }
    let (h, at) = (study(db, platform, now)?, window(now));
    let day: Vec<_> = sent.iter().filter(|t| now - **t < Duration::hours(24)).collect();
    if !h.ready() {
        // Jatah sehari dibagi ke beberapa jendela, supaya tidak habis di jam yang sama terus.
        let max = s.posts_per_day.div_ceil(4) as usize;
        let here = day.iter().filter(|t| window(***t) == at && now - ***t < Duration::hours(WIDE as i64)).count();
        return Ok((max > 0 && here >= max).then(|| next(now, |_| true)).flatten().map(|t| (t, format!("Menunggu jam {}: jam posting disebar dulu untuk mencari yang paling ramai", label(window(t))))));
    }
    if h.quiet(at) {
        return Ok(next(now, |w| !h.quiet(w)).map(|t| (t, format!("Menunggu jam {}: klip yang terbit jam {} biasanya sepi", label(window(t)), label(at)))));
    }
    let best = h.best();
    let half = s.posts_per_day.div_ceil(2) as usize;
    let outside = day.iter().filter(|t| !best.contains(&window(***t))).count();
    if !best.is_empty() && !best.contains(&at) && half > 0 && outside >= half {
        return Ok(next(now, |w| best.contains(&w)).map(|t| (t, format!("Menunggu jam {}: separuh jatah harian disimpan untuk jam yang paling ramai", label(window(t))))));
    }
    Ok(None)
}

/// Jam untuk saran jadwal: yang terbukti ramai dulu, lalu jam umum.
pub fn suggest(db: &Db, n: usize) -> Result<Vec<u32>> {
    let mut l: Vec<u32> = study(db, "youtube", Utc::now())?.best().into_iter().map(|w| w as u32 * WIDE + 1).collect();
    for h in [19, 12, 17, 20, 9, 15, 21, 7] {
        if !l.contains(&h) {
            l.push(h);
        }
    }
    l.truncate(n);
    Ok(l)
}

fn times(r: f64) -> String {
    format!("{r:.1}x").replace('.', ",")
}

pub fn advice(db: &Db) -> Result<Vec<String>> {
    let h = study(db, "youtube", Utc::now())?;
    let known: Vec<(usize, &Window)> = h.windows.iter().enumerate().filter(|(_, w)| w.videos >= OWN).collect();
    if !h.ready() {
        let n: usize = h.windows.iter().map(|w| w.videos).sum();
        return Ok(if n == 0 { vec![] } else { vec![format!("Jam upload terbaik belum diketahui: baru {} dari {COMPARED} rentang jam yang datanya cukup, dari {n} video. Jangan menyimpulkan apa pun soal jam.", known.len())] });
    }
    let mut out = vec![format!("Views menurut jam terbit (waktu komputer ini) dibanding biasanya: {}. Antrean posting sudah mengikuti ini.", known.iter().map(|(i, w)| format!("{} {} dari {} video", label(*i), times(w.ratio), w.videos)).collect::<Vec<_>>().join("; "))];
    if h.days.iter().all(|d| d.videos >= 5) {
        out.push(format!("Hari kerja {}, akhir pekan {}.", times(h.days[0].ratio), times(h.days[1].ratio)));
    }
    Ok(out)
}

pub fn report(db: &Db) -> Result<Value> {
    let h = study(db, "youtube", Utc::now())?;
    let best = h.best();
    Ok(json!({"ready":h.ready(),"need":COMPARED,"known":h.windows.iter().filter(|w| w.videos >= OWN).count(),"windows":h.windows.iter().enumerate().map(|(i, w)| json!({
        "label":label(i),"videos":w.videos,"enough":w.videos >= OWN,"ratio":w.ratio,"best":best.contains(&i),"quiet":h.quiet(i)})).collect::<Vec<_>>()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::MetricSample;
    use chrono::TimeZone;
    use rusqlite::params;

    fn at(day: i64, hour: u32) -> DateTime<Utc> {
        let d = (Local::now() - Duration::days(day)).date_naive().and_hms_opt(hour, 10, 0).unwrap();
        Local.from_local_datetime(&d).earliest().unwrap().with_timezone(&Utc)
    }

    fn post(db: &Db, t: DateTime<Utc>, views: i64) {
        let clip = db.create_clip(None, "auto", None, None, None, "{}").unwrap();
        let id = format!("p{clip}");
        db.conn.execute("INSERT INTO publications(id,clip_id,platform,account,status,confirmed_at,created_at,updated_at) VALUES(?1,?2,'youtube','yt:x','published',?3,?3,?3)", params![id, clip, t]).unwrap();
        db.add_metrics(&id, &MetricSample { captured_at: t + Duration::hours(25), views: Some(views), ..Default::default() }).unwrap();
    }

    #[test]
    fn posting_moves_to_the_busy_hours() {
        let db = Db::open_in_memory().unwrap();
        let s = Settings { posts_per_day: 4, best_hours: true, ..Default::default() };
        // Belum ada data: paling banyak satu per jendela, sisanya ke jendela berikutnya.
        let now = at(0, 10);
        assert!(wait(&db, &s, "youtube", &[], now).unwrap().is_none());
        let (t, _) = wait(&db, &s, "youtube", &[now - Duration::minutes(30)], now).unwrap().unwrap();
        assert_eq!(t.with_timezone(&Local).format("%H:%M:%S").to_string(), "12:00:00");
        for d in 3..8 {
            post(&db, at(d, 1), 50);
            post(&db, at(d, 10), 400);
            post(&db, at(d, 19), 2000);
        }
        let h = study(&db, "youtube", now).unwrap();
        assert!(h.ready());
        assert_eq!(h.best(), [6]);
        // Jam sepi dihindari, jam biasa boleh sampai separuh jatah, jam ramai selalu boleh.
        let hour = |t: DateTime<Utc>| t.with_timezone(&Local).hour();
        assert_eq!(hour(wait(&db, &s, "youtube", &[], at(0, 1)).unwrap().unwrap().0), 3);
        assert!(wait(&db, &s, "youtube", &[at(0, 9)], now).unwrap().is_none());
        assert_eq!(hour(wait(&db, &s, "youtube", &[at(0, 9), at(0, 6)], now).unwrap().unwrap().0), 18);
        assert!(wait(&db, &s, "youtube", &[at(0, 9), at(0, 6), at(0, 12)], at(0, 19)).unwrap().is_none());
        assert!(wait(&db, &Settings { best_hours: false, ..s }, "youtube", &[], at(0, 1)).unwrap().is_none());
        assert_eq!(suggest(&db, 2).unwrap(), [19, 12]);
        assert!(advice(&db).unwrap()[0].contains("18.00–21.00"));
    }

    #[test]
    fn one_viral_video_does_not_pick_the_hour() {
        let db = Db::open_in_memory().unwrap();
        for d in 3..7 {
            for h in [1, 10, 19] {
                post(&db, at(d, h), if (d, h) == (3, 1) { 9_000_000 } else { 300 });
            }
        }
        let h = study(&db, "youtube", Utc::now()).unwrap();
        assert!(h.ready() && h.windows[0].ratio < 1.5, "{:?}", h.windows);
    }
}
