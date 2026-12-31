//! Kabar untuk pengguna: selamat saat views atau SEO membaik, peringatan beserta sarannya saat turun.
//! Views dibandingkan dengan post sendiri di platform dan umur yang sama, karena angkanya sendiri selalu bertambah.

use crate::analytics::{MetricRow, age_bucket};
use crate::db::Db;
use crate::seo::Report;
use anyhow::Result;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};

/// Pembanding paling sedikit, supaya satu post kebetulan ramai tidak jadi patokan.
const MIN_PEERS: usize = 3;
const MILESTONES: &[i64] = &[100, 1_000, 10_000, 100_000, 1_000_000, 10_000_000];

struct News {
    key: String,
    good: bool,
    title: String,
    body: String,
    tip: String,
}

fn thousands(n: i64) -> String {
    let s = n.to_string();
    s.chars().enumerate().flat_map(|(i, c)| (i > 0 && (s.len() - i).is_multiple_of(3)).then_some('.').into_iter().chain([c])).collect()
}

fn save(db: &Db, clip: i64, n: News) -> Result<()> {
    db.conn.execute(
        "INSERT INTO news(key,at,good,title,body,tip,clip_id) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(key) DO NOTHING",
        params![n.key, Utc::now(), n.good, n.title, n.body, n.tip, clip],
    )?;
    Ok(())
}

fn weakest(r: Option<&Report>) -> Option<String> {
    r?.checks.iter().filter(|c| !c.ok).max_by_key(|c| c.max).map(|c| c.tip.clone())
}

pub fn report(db: &Db, clip: i64) -> Result<Option<Report>> {
    let j: Option<Option<String>> = db.conn.query_row("SELECT seo_json FROM clips WHERE id=?1", [clip], |r| r.get(0)).optional()?;
    Ok(j.flatten().and_then(|j| serde_json::from_str(&j).ok()))
}

/// Skor dari pemeriksaan yang ada di kedua laporan. Riset kata kunci tidak selalu ikut, jadi tidak boleh terlihat sebagai penurunan.
fn versus(a: &Report, b: &Report) -> (i64, i64) {
    let of = |x: &Report, y: &Report| {
        let l: Vec<_> = x.checks.iter().filter(|c| y.checks.iter().any(|d| d.label == c.label)).collect();
        let max: u32 = l.iter().map(|c| c.max).sum();
        (l.iter().map(|c| c.points).sum::<u32>() * 100 / max.max(1)) as i64
    };
    (of(a, b), of(b, a))
}

/// Dipanggil tepat sebelum laporan baru disimpan.
pub fn seo(db: &Db, clip: i64, new: &Report) -> Result<()> {
    let tip = weakest(Some(new)).unwrap_or_default();
    // Dua perubahan bisa jatuh di milidetik yang sama.
    let stamp = uuid::Uuid::new_v4();
    if let Some(old) = report(db, clip)? {
        let (a, b) = versus(&old, new);
        if (b - a).abs() >= 5 {
            let good = b > a;
            save(db, clip, News {
                key: format!("seo:{clip}:{stamp}"), good,
                title: if good { "Selamat, SEO klipmu membaik!" } else { "SEO klipmu turun" }.into(),
                body: format!("Skornya dari {a} jadi {b}."), tip: if good { String::new() } else { tip },
            })?;
        }
        return Ok(());
    }
    let mut st = db.conn.prepare("SELECT seo_json FROM clips WHERE id<>?1 AND seo_json IS NOT NULL ORDER BY id DESC LIMIT 5")?;
    let old: Vec<Report> = st.query_map([clip], |r| r.get::<_, String>(0))?.filter_map(|j| serde_json::from_str(&j.ok()?).ok()).collect();
    if old.len() < MIN_PEERS {
        return Ok(());
    }
    let pairs: Vec<_> = old.iter().map(|o| versus(o, new)).collect();
    let n = pairs.len() as i64;
    let (a, b) = (pairs.iter().map(|p| p.0).sum::<i64>() / n, pairs.iter().map(|p| p.1).sum::<i64>() / n);
    if (b - a).abs() >= 10 {
        let good = b > a;
        save(db, clip, News {
            key: format!("seo:{clip}"), good,
            title: if good { "Selamat, SEO klip barumu lebih bagus!" } else { "SEO klip barumu di bawah biasanya" }.into(),
            body: format!("Skornya {b}, rata-rata {n} klip sebelumnya {a}."), tip: if good { String::new() } else { tip },
        })?;
    }
    Ok(())
}

/// Views terbaru satu post dan yang biasa didapat post sebelumnya di platform dan umur yang sama.
pub struct Usual {
    pub views: i64,
    pub age: i64,
    pub usual: i64,
    /// Pembandingnya sudah cukup untuk dipercaya.
    pub enough: bool,
}

pub fn usual(rows: &[MetricRow], publication: &str) -> Option<Usual> {
    let bucket = |m: &MetricRow| age_bucket(m.published_at, m.sample.captured_at);
    let mine = rows.iter().filter(|m| m.publication_id == publication).max_by_key(|m| m.sample.captured_at)?;
    let (views, age) = (mine.sample.views?, bucket(mine)?);
    // Satu post bisa diambil angkanya berkali-kali; yang dihitung hanya yang terakhir pada umur itu.
    let mut peers: std::collections::HashMap<&str, &MetricRow> = Default::default();
    for m in rows.iter().filter(|m| m.publication_id != publication && m.platform == mine.platform && m.published_at < mine.published_at && bucket(m) == Some(age) && m.sample.views.is_some()) {
        let x = peers.entry(&m.publication_id).or_insert(m);
        if m.sample.captured_at > x.sample.captured_at {
            *x = m;
        }
    }
    let mut peers: Vec<_> = peers.into_values().collect();
    peers.sort_by_key(|m| std::cmp::Reverse(m.published_at));
    let mut l: Vec<i64> = peers.iter().take(10).filter_map(|m| m.sample.views).collect();
    l.sort_unstable();
    Some(Usual { views, age, usual: l.get(l.len() / 2).copied().unwrap_or(0).max(1), enough: l.len() >= MIN_PEERS })
}

/// Dipanggil setelah metrik baru sebuah post tersimpan.
pub fn views(db: &Db, publication: &str) -> Result<()> {
    let (platform, clip): (String, i64) = db.conn.query_row("SELECT platform,clip_id FROM publications WHERE id=?1", [publication], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let Some(Usual { views: v, age, usual, enough }) = usual(&db.metric_rows()?, publication) else { return Ok(()) };
    let name = crate::publish::platform_label(&platform);
    let when = match age { 24 => "sehari", 72 => "tiga hari", _ => "seminggu" };
    let key = format!("views:{publication}:{age}");
    let said = format!("{} views dalam {when} di {name}. Biasanya sekitar {}.", thousands(v), thousands(usual));
    let far = enough && (v - usual).abs() >= 10;
    if far && v * 10 >= usual * 13 {
        save(db, clip, News { key, good: true, title: format!("Selamat, views naik {}%!", (v - usual) * 100 / usual), body: said, tip: String::new() })
    } else if far && v * 10 <= usual * 7 {
        let tip = weakest(report(db, clip)?.as_ref()).unwrap_or_else(|| "Coba hook yang langsung ke kejadiannya, dan posting di jam lain.".into());
        save(db, clip, News { key, good: false, title: format!("Views turun {}%", (usual - v) * 100 / usual), body: said, tip })
    } else if let Some(m) = MILESTONES.iter().rev().find(|m| v >= **m) {
        save(db, clip, News {
            key: format!("capai:{publication}:{m}"), good: true, title: format!("Selamat, tembus {} views!", thousands(*m)),
            body: format!("Sudah {} views di {name}.", thousands(v)), tip: String::new(),
        })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::MetricSample;
    use chrono::Duration;

    fn list(db: &Db) -> Vec<(bool, String, String)> {
        let mut st = db.conn.prepare("SELECT good,title,tip FROM news ORDER BY id").unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|r| r.unwrap()).collect()
    }

    fn post(db: &Db, n: i64, views: i64) {
        let clip = db.create_clip(None, "auto", None, None, None, "{}").unwrap();
        let (id, at) = (format!("p{n}"), Utc::now() - Duration::hours(1000 - n * 30));
        db.conn.execute("INSERT INTO publications(id,clip_id,platform,account,status,confirmed_at,created_at,updated_at) VALUES(?1,?2,'youtube','yt:x','published',?3,?3,?3)", params![id, clip, at]).unwrap();
        db.add_metrics(&id, &MetricSample { captured_at: at + Duration::hours(25), views: Some(views), ..Default::default() }).unwrap();
        views_twice(db, &id);
    }

    fn views_twice(db: &Db, id: &str) {
        views(db, id).unwrap();
        views(db, id).unwrap();
    }

    #[test]
    fn praises_and_warns_against_own_usual_views() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(&d.path().join("t.db")).unwrap();
        for (n, v) in [(1, 50), (2, 60), (3, 55)] {
            post(&db, n, v);
        }
        assert!(list(&db).is_empty(), "belum cukup pembanding: {:?}", list(&db));
        post(&db, 4, 58);
        assert!(list(&db).is_empty());
        post(&db, 5, 90);
        post(&db, 6, 20);
        post(&db, 7, 1_250);
        let l = list(&db);
        assert_eq!(l.len(), 3, "{l:?}");
        assert!(l[0].0 && l[0].1.contains("naik"));
        assert!(!l[1].0 && l[1].1.contains("turun") && !l[1].2.is_empty());
        assert!(l[2].0);
        assert_eq!(thousands(1_250_000), "1.250.000");
    }

    #[test]
    fn seo_edits_are_compared_on_shared_checks_only() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(&d.path().join("t.db")).unwrap();
        let clip = db.create_clip(None, "auto", None, None, None, "{}").unwrap();
        let tags: Vec<String> = ["#a", "#b", "#c"].map(String::from).to_vec();
        let r = crate::seo::Research { keywords: vec![], ..Default::default() };
        let good = |t: &str| crate::seo::score(t, "Dia tidak sadar", "Momen paling tegang di turnamen", &tags, 60.0, Some(&r));
        db.set_clip_seo(clip, &good("Momen tegang saat turnamen besar")).unwrap();
        db.set_clip_seo(clip, &good("Momen tegang saat turnamen kecil")).unwrap();
        assert!(list(&db).is_empty());
        db.set_clip_seo(clip, &good("Tegang")).unwrap();
        db.set_clip_seo(clip, &good("Momen tegang saat turnamen besar")).unwrap();
        let l = list(&db);
        assert_eq!(l.iter().map(|x| x.0).collect::<Vec<_>>(), [false, true]);
        assert!(l[0].2.contains("judul"));
    }
}
