//! Tulis post, kalender, jadwal rutin, ide, pustaka, dan analitik yang disimpan di komputer ini.
//! Bentuk jawabannya sama dengan `social`, jadi layarnya tidak perlu tahu mesin mana yang dipakai.

use crate::config::Settings;
use crate::db::Db;
use crate::direct::{Hub, is_own};
use crate::model::{ClipStatus, PublicationStatus as S};
use crate::openpost::{enc, mime};
use crate::paths;
use crate::publish::SharedDb;
use crate::snapshot::rows;
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Utc};
use rusqlite::params;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn t<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("").trim()
}

fn id(a: &Value) -> Result<i64> {
    a["id"].as_i64().or_else(|| a["id"].as_str()?.parse().ok()).context("pilih dulu itemnya")
}

fn when(v: &Value) -> Option<DateTime<Utc>> {
    v.as_str()?.parse().ok()
}

pub async fn call(db: &SharedDb, s: &Settings, hub: &Hub, name: &str, a: &Value) -> Result<Value> {
    let lock = || db.lock().unwrap_or_else(|e| e.into_inner());
    Ok(match name {
        "posts.list" => posts(&lock(), a)?,
        "posts.create" => {
            // Diperiksa sebelum database dikunci, karena membaca video butuh waktu.
            let files: Vec<PathBuf> = a["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(PathBuf::from)
                .chain(a["media"].as_array().into_iter().flatten().filter_map(|m| lock().conn.query_row("SELECT path FROM library WHERE id=?1", [m["id"].as_i64()?], |r| r.get::<_, String>(0)).ok()).map(PathBuf::from)).collect();
            let info = match files.iter().find(|f| f.is_file() && mime(f).starts_with("video/")) {
                Some(f) => crate::render::probe(s, f).await.ok(),
                None => None,
            };
            let mut a = a.clone();
            if let Some(t) = a["thumbnail"].as_str().filter(|t| !t.is_empty()) {
                a["thumbnail"] = json!(crate::upload::thumbnail(Path::new(t))?);
            }
            create(&lock(), &a, info)?
        }
        "posts.publish" => {
            let (db, i) = (lock(), id(a)?);
            let plan = plan(&db, i)?;
            queue(&db, i, &plan, None)?;
            json!({"id":i})
        }
        "posts.cancel" => {
            let (db, i) = (lock(), id(a)?);
            let p = plan(&db, i)?;
            let pubs = db.publications_for_clip(i)?;
            if pubs.is_empty() || pubs.iter().any(|p| p.status != S::Queued.code() || p.request_id.is_some()) {
                bail!("post ini sudah mulai dikirim, jadi tidak bisa dibatalkan");
            }
            remove_pubs(&db, i)?;
            set_plan(&db, i, &p, "cancelled")?;
            json!({"id":i})
        }
        "posts.retry" => {
            let db = lock();
            let mut n = 0;
            for p in db.publications_for_clip(id(a)?)? {
                n += db.requeue_publication(&p.id)? as i32;
            }
            if n == 0 {
                bail!("tidak ada tujuan yang perlu dicoba lagi");
            }
            json!({"retried":n})
        }
        "posts.delete" => {
            let (db, i) = (lock(), id(a)?);
            plan(&db, i)?;
            if !db.publications_for_clip(i)?.is_empty() {
                bail!("post yang sudah dikirim tetap disimpan di riwayat");
            }
            db.conn.execute("DELETE FROM clip_events WHERE clip_id=?1", [i])?;
            db.conn.execute("DELETE FROM clips WHERE id=?1 AND kind='post'", [i])?;
            json!({"id":i})
        }
        "slots.list" => json!(rows(&lock(), "SELECT id,day AS local_day_of_week,hour AS local_hour,minute AS local_minute FROM slots ORDER BY day,hour,minute", [])?),
        "slots.add" => {
            let n = |k: &str, max: i64| a[k].as_i64().filter(|x| (0..max).contains(x)).context("waktu tidak valid");
            lock().conn.execute("INSERT OR IGNORE INTO slots(day,hour,minute) VALUES(?1,?2,?3)", params![n("day", 7)?, n("hour", 24)?, n("minute", 60)?])?;
            json!({})
        }
        "slots.suggest" => {
            let n = a["per_day"].as_i64().unwrap_or(2).clamp(1, 8) as usize;
            let db = lock();
            let hours = crate::hours::suggest(&db, n)?;
            for d in 0..7 {
                for h in &hours {
                    db.conn.execute("INSERT OR IGNORE INTO slots(day,hour,minute) VALUES(?1,?2,0)", params![d, h])?;
                }
            }
            json!({})
        }
        "slots.delete" => {
            lock().conn.execute("DELETE FROM slots WHERE id=?1", [id(a)?])?;
            json!({})
        }
        "slots.next" => json!({"slot_time":next_slot(&lock(), Local::now())?}),
        "ideas.list" => {
            let q = format!("%{}%", t(a, "search"));
            json!({"items":rows(&lock(), "SELECT id,text,updated_at,0 AS revision FROM ideas WHERE text LIKE ?1 ORDER BY updated_at DESC LIMIT 200", [q])?})
        }
        "ideas.save" => {
            let text = Some(t(a, "text")).filter(|x| !x.is_empty()).context("tulis idenya dulu")?;
            let db = lock();
            if a["id"].is_null() {
                db.conn.execute("INSERT INTO ideas(text,updated_at) VALUES(?1,?2)", params![text, Utc::now()])?;
            } else {
                db.conn.execute("UPDATE ideas SET text=?2, updated_at=?3 WHERE id=?1", params![id(a)?, text, Utc::now()])?;
            }
            json!({})
        }
        "ideas.delete" => {
            lock().conn.execute("DELETE FROM ideas WHERE id=?1", [id(a)?])?;
            json!({})
        }
        "media.list" => {
            let q = format!("%{}%", t(a, "search"));
            let mut l = rows(&lock(), "SELECT id,name AS original_filename,path,size,created_at FROM library WHERE name LIKE ?1 ORDER BY id DESC LIMIT 200", [q])?;
            for m in &mut l {
                m["mime_type"] = json!(mime(Path::new(m["path"].as_str().unwrap_or(""))));
                m["can_delete"] = json!(true);
            }
            json!({"total":l.len(),"media":l})
        }
        "media.upload" => {
            let src = PathBuf::from(t(a, "path"));
            let name = src.file_name().and_then(|n| n.to_str()).context("pilih berkas dulu")?.to_string();
            let dir = paths::data_dir().join("pustaka");
            std::fs::create_dir_all(&dir)?;
            let dst = dir.join(format!("{}-{name}", &uuid::Uuid::new_v4().simple().to_string()[..8]));
            let size = tokio::fs::copy(&src, &dst).await.context("berkas tidak bisa disalin")?;
            let db = lock();
            db.conn.execute("INSERT INTO library(name,path,size,created_at) VALUES(?1,?2,?3,?4)", params![name, dst.to_string_lossy(), size as i64, Utc::now()])?;
            json!({"id":db.conn.last_insert_rowid()})
        }
        "media.delete" => {
            let i = id(a)?;
            let path: String = lock().conn.query_row("SELECT path FROM library WHERE id=?1", [i], |r| r.get(0)).context("media tidak ditemukan")?;
            if rows(&lock(), "SELECT 1 AS x FROM clips c JOIN publications p ON p.clip_id=c.id WHERE c.kind='post' AND p.status NOT IN ('published','failed') AND instr(c.plan_json, ?1)>0", [json!(path).to_string()])?.is_empty() {
                std::fs::remove_file(&path).ok();
                lock().conn.execute("DELETE FROM library WHERE id=?1", [i])?;
            } else {
                bail!("media ini masih dipakai post yang belum terbit");
            }
            json!({})
        }
        "analytics.get" => analytics(&lock(), a["days"].as_i64().unwrap_or(30).clamp(1, 3650))?,
        "analytics.refresh" => {
            let n = refresh(db, hub).await?;
            json!({"updated":n})
        }
        "inbox.comments" => comments(db, hub, t(a, "search")).await?,
        "inbox.summary" | "inbox.messages" | "inbox.thread" | "inbox.send" | "inbox.action" | "inbox.state" | "inbox.refresh" => bail!("pesan dan balasan belum tersedia di mesin posting bawaan. Balas langsung di aplikasi medsosnya."),
        "links.list" | "links.create" => bail!("link pendek butuh server, jadi hanya ada lewat OpenPost"),
        "notifications.list" | "notifications.read" => bail!("pemberitahuan ada di halaman Automation"),
        _ => bail!("perintah tidak dikenal: {name}; mesin posting: {}", s.posting_engine),
    })
}

fn plan(db: &Db, i: i64) -> Result<Value> {
    let c = db.clip(i)?.filter(|c| c.kind == "post").context("post tidak ditemukan. Klip otomatis diatur di halaman Klip dan Publikasi.")?;
    Ok(serde_json::from_str(c.plan_json.as_deref().unwrap_or("{}"))?)
}

fn set_plan(db: &Db, i: i64, p: &Value, state: &str) -> Result<()> {
    let mut p = p.clone();
    p["state"] = json!(state);
    db.conn.execute("UPDATE clips SET plan_json=?2, updated_at=?3 WHERE id=?1", params![i, p.to_string(), Utc::now()])?;
    Ok(())
}

fn remove_pubs(db: &Db, clip: i64) -> Result<()> {
    db.conn.execute("DELETE FROM publication_events WHERE publication_id IN (SELECT id FROM publications WHERE clip_id=?1)", [clip])?;
    db.conn.execute("DELETE FROM publications WHERE clip_id=?1", [clip])?;
    Ok(())
}

/// Masukkan post ke antrean, sekarang atau pada waktunya.
fn queue(db: &Db, clip: i64, plan: &Value, at: Option<DateTime<Utc>>) -> Result<()> {
    let acc: Vec<(String, String)> = plan["accounts"].as_array().into_iter().flatten().map(|x| (t(x, "platform").to_string(), t(x, "id").to_string())).collect();
    if acc.is_empty() {
        bail!("pilih minimal satu akun");
    }
    for (pf, a) in &acc {
        if db.account(a)?.is_none_or(|x| &x.platform != pf) {
            bail!("akunnya sudah tidak tersambung");
        }
        let p = db.ensure_publication(clip, pf, a)?;
        db.conn.execute("UPDATE publications SET by_user=1, retry_at=?2 WHERE id=?1 AND status='queued'", params![p, at])?;
    }
    set_plan(db, clip, plan, "queued")
}

fn create(db: &Db, a: &Value, info: Option<crate::render::MediaInfo>) -> Result<Value> {
    let (mode, key) = (t(a, "mode"), t(a, "key"));
    if key.is_empty() {
        bail!("kunci aksi kosong");
    }
    // Tombol yang ditekan dua kali tidak membuat dua post.
    if let Some(x) = rows(db, "SELECT id FROM clips WHERE kind='post' AND json_extract(plan_json,'$.key')=?1", [key])?.first() {
        return Ok(x.clone());
    }
    let mut files: Vec<PathBuf> = a["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(PathBuf::from).collect();
    for m in a["media"].as_array().into_iter().flatten() {
        let p: String = db.conn.query_row("SELECT path FROM library WHERE id=?1", [id(m)?], |r| r.get(0)).context("media tidak ditemukan di pustaka")?;
        files.push(p.into());
    }
    if let Some(f) = files.iter().find(|f| !f.is_file()) {
        bail!("berkas tidak ditemukan: {}", f.display());
    }
    let text = t(a, "text");
    let video = files.iter().filter(|f| mime(f).starts_with("video/")).count();
    if text.is_empty() && files.is_empty() {
        bail!("tulis isi post atau tambahkan media");
    }
    if video > 0 && files.len() > 1 {
        bail!("pakai satu video saja, atau beberapa foto");
    }
    if t(a, "kind") == "story" {
        bail!("Story belum didukung mesin posting bawaan");
    }
    let accounts: Vec<&Value> = a["accounts"].as_array().into_iter().flatten().collect();
    if mode != "draft" {
        if accounts.is_empty() {
            bail!("pilih minimal satu akun");
        }
        for x in &accounts {
            if !is_own(t(x, "id")) {
                bail!("akun ini milik OpenPost. Pilih akun yang tersambung langsung.");
            }
            if video == 0 && ["youtube", "instagram"].contains(&t(x, "platform")) {
                bail!("{} butuh video. Lepas pilihannya atau tambahkan video.", crate::publish::platform_label(t(x, "platform")));
            }
            if let Some(m) = info.as_ref().and_then(|m| crate::upload::problem(t(x, "platform"), m)) {
                bail!("{m}. Lepas akun itu atau pendekkan videonya di editor.");
            }
        }
    }
    let at = match mode {
        "schedule" => Some(when(&a["at"]).filter(|d| *d > Utc::now()).context("pilih waktu terbit yang belum lewat")?),
        _ => None,
    };
    let title = Some(t(a, "title")).filter(|x| !x.is_empty()).unwrap_or_else(|| text.lines().next().unwrap_or("Post"));
    let title: String = title.chars().take(100).collect();
    let privacy = Some(t(a, "privacy")).filter(|p| ["public", "unlisted", "private"].contains(p)).unwrap_or("");
    let plan = json!({"key":key,"files":files,"accounts":accounts,"privacy":privacy,"kids":a["kids"].as_bool().unwrap_or(false),"thumbnail":a["thumbnail"].as_str().filter(|x| !x.is_empty()),
        "kind":if t(a, "kind").is_empty() && info.as_ref().is_some_and(crate::upload::regular) { "video" } else { t(a, "kind") }});
    let tx = db.conn.unchecked_transaction()?;
    let now = Utc::now();
    db.conn.execute(
        "INSERT INTO clips(kind,status,plan_json,output_path,title,description,created_at,updated_at,duration_s) VALUES('post',?1,?2,?3,?4,?5,?6,?6,?7)",
        params![ClipStatus::Queued.code(), plan.to_string(), files.first().map(|f| f.to_string_lossy()), title, text, now, info.map(|m| m.duration)],
    )?;
    let i = db.conn.last_insert_rowid();
    if mode == "draft" {
        set_plan(db, i, &plan, "draft")?;
    } else {
        queue(db, i, &plan, at)?;
    }
    tx.commit()?;
    Ok(json!({"id":i,"revision":0}))
}

fn posts(db: &Db, a: &Value) -> Result<Value> {
    let (from, to) = (when(&a["calendar_from"]), when(&a["calendar_before"]));
    let pubs = rows(db, "SELECT clip_id,platform,status,retry_at,attempts,request_id,confirmed_at,submitted_at,last_error,post_url FROM publications", [])?;
    let mut out = vec![];
    for mut c in rows(db, "SELECT id,kind,title,description,created_at,json_extract(plan_json,'$.state') AS state FROM clips WHERE status<>'imported' ORDER BY id DESC LIMIT 1000", [])? {
        let mine: Vec<&Value> = pubs.iter().filter(|p| p["clip_id"] == c["id"]).collect();
        let post = c["kind"] == "post";
        if mine.is_empty() && !post {
            continue;
        }
        let is = |s: S| mine.iter().any(|p| p["status"] == s.code());
        let planned = mine.iter().filter(|p| p["status"] == "queued" && p["request_id"].is_null() && p["attempts"] == 0).filter_map(|p| when(&p["retry_at"])).max();
        let status = if mine.is_empty() {
            c["state"].as_str().unwrap_or("draft").to_string()
        } else if is(S::Failed) || is(S::NeedsCheck) {
            "failed".into()
        } else if mine.iter().all(|p| p["status"] == "published") {
            "published".into()
        } else if planned.is_some_and(|t| t > Utc::now()) {
            "scheduled".into()
        } else {
            "publishing".into()
        };
        let done = mine.iter().filter_map(|p| when(&p["confirmed_at"])).max();
        let at = done.or(planned).or(when(&c["created_at"]));
        if from.is_some_and(|f| at.is_none_or(|t| t < f)) || to.is_some_and(|f| at.is_none_or(|t| t >= f)) {
            continue;
        }
        c["status"] = json!(status);
        c["auto"] = json!(!post);
        c["source_text"] = c["description"].take();
        c["revision"] = json!(0);
        c["scheduled_at"] = json!(planned);
        c["published_at"] = json!(done);
        c["renditions"] = mine.iter().map(|p| json!({"platform":p["platform"],"error_message":if p["status"] == "published" { Value::Null } else { p["last_error"].clone() },"external_url":p["post_url"]})).collect();
        out.push(c);
    }
    let limit = a["limit"].as_u64().unwrap_or(50).clamp(1, 500) as usize;
    let skip = a["offset"].as_u64().unwrap_or(0) as usize;
    let q = t(a, "search").to_lowercase();
    let hit = |c: &Value| q.is_empty() || format!("{} {}", c["title"], c["source_text"]).to_lowercase().contains(&q);
    Ok(json!({"items":out.into_iter().filter(hit).skip(skip).take(limit).collect::<Vec<_>>()}))
}

/// Jam rutin berikutnya yang belum dipakai post lain.
fn next_slot(db: &Db, now: DateTime<Local>) -> Result<Option<DateTime<Utc>>> {
    let slots = rows(db, "SELECT day,hour,minute FROM slots", [])?;
    let taken: Vec<DateTime<Utc>> = rows(db, "SELECT retry_at FROM publications WHERE status='queued' AND retry_at IS NOT NULL", [])?.iter().filter_map(|x| when(&x["retry_at"])).collect();
    let mut best: Option<DateTime<Utc>> = None;
    for d in 0..28 {
        let day = (now + Duration::days(d)).date_naive();
        for s in slots.iter().filter(|s| s["day"].as_i64() == Some(day.weekday().num_days_from_sunday() as i64)) {
            let Some(at) = day.and_hms_opt(s["hour"].as_u64().unwrap_or(0) as u32, s["minute"].as_u64().unwrap_or(0) as u32, 0).and_then(|x| Local.from_local_datetime(&x).earliest()) else { continue };
            let u = at.with_timezone(&Utc);
            if at > now + Duration::minutes(2) && !taken.iter().any(|t| (*t - u).num_seconds().abs() < 60) && best.is_none_or(|b| u < b) {
                best = Some(u);
            }
        }
        if best.is_some() {
            break;
        }
    }
    Ok(best)
}

fn analytics(db: &Db, days: i64) -> Result<Value> {
    let since = Utc::now() - Duration::days(days);
    let mut content = rows(db, "SELECT p.platform,p.post_url AS external_url,p.confirmed_at,c.title,m.views,m.likes,m.comments,m.shares
        FROM publications p JOIN clips c ON c.id=p.clip_id LEFT JOIN metrics m ON m.id=(SELECT MAX(id) FROM metrics x WHERE x.publication_id=p.id)
        WHERE p.status='published' AND p.confirmed_at>=?1 ORDER BY COALESCE(m.views,0) DESC, p.confirmed_at DESC LIMIT 20", [since])?;
    for c in &mut content {
        let n = |k: &str| c[k].as_i64().unwrap_or(0);
        let e = n("likes") + n("comments") + n("shares");
        c["engagement"] = json!(e);
        c["visibility"] = if c["views"].is_null() { Value::Null } else { json!({"value":c["views"]}) };
    }
    let accounts: Vec<Value> = db.accounts()?.into_iter().map(|a| json!({"platform":a.platform,"username":a.name,"error_message":a.error,
        "follower_series":a.followers.map(|f| vec![json!({"value":f})]).unwrap_or_default()})).collect();
    Ok(json!({"accounts":accounts,"content":content,"follower_series":[]}))
}

/// Ambil angka terbaru untuk post 90 hari terakhir.
async fn refresh(db: &SharedDb, hub: &Hub) -> Result<usize> {
    let list = db.lock().unwrap().published_for_metrics()?;
    let mut n = 0;
    for (p, _, at) in list {
        if !is_own(&p.account) || Utc::now() - at > Duration::days(90) {
            continue;
        }
        if let Some(m) = hub.metrics(&p).await? {
            db.lock().unwrap().add_metrics(&p.id, &m)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Komentar terbaru di kanal YouTube, dibaca saja.
async fn comments(db: &SharedDb, hub: &Hub, search: &str) -> Result<Value> {
    let acc: Vec<_> = db.lock().unwrap().accounts()?.into_iter().filter(|a| a.platform == "youtube" && a.active).collect();
    let mut out = vec![];
    for a in acc {
        let q = if search.is_empty() { String::new() } else { format!("&searchTerms={}", enc(search)) };
        let v = hub.youtube(&a.id, &format!("commentThreads?part=snippet&maxResults=50&order=time&textFormat=plainText&allThreadsRelatedToChannelId={}{q}", enc(&a.id[3..]))).await?;
        for i in v["items"].as_array().into_iter().flatten() {
            let s = &i["snippet"]["topLevelComment"]["snippet"];
            let video = i["snippet"]["videoId"].as_str().unwrap_or("");
            out.push(json!({"id":i["id"],"platform":"youtube","author_name":s["authorDisplayName"],"body":s["textDisplay"],"created_at":s["publishedAt"],"read_at":s["publishedAt"],
                "can_reply":false,"provider_post_url":format!("https://www.youtube.com/watch?v={}&lc={}", enc(video), enc(i["id"].as_str().unwrap_or("")))}));
        }
    }
    Ok(json!({"items":out}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::AccountRow;
    use std::sync::{Arc, Mutex};

    fn setup() -> (SharedDb, Settings, Hub) {
        let db = Db::open_in_memory().unwrap();
        db.save_account(&AccountRow { id: "fb:1".into(), platform: "facebook".into(), name: "Halaman".into(), active: true, error: None, followers: None }).unwrap();
        (Arc::new(Mutex::new(db)), Settings::default(), Hub::new(crate::direct::Hosts::fake("http://127.0.0.1:9")).unwrap())
    }

    #[tokio::test]
    async fn schedules_cancels_and_never_doubles() {
        let (db, s, hub) = setup();
        let at = (Utc::now() + Duration::hours(3)).to_rfc3339();
        let a = json!({"text":"Halo\ndunia","mode":"schedule","at":at,"key":"k1","accounts":[{"id":"fb:1","platform":"facebook"}]});
        let go = |n: &'static str, a: Value| { let (db, s, hub) = (&db, &s, &hub); async move { call(db, s, hub, n, &a).await } };
        let i = go("posts.create", a.clone()).await.unwrap()["id"].clone();
        assert_eq!(go("posts.create", a.clone()).await.unwrap()["id"], i);
        let l = go("posts.list", json!({})).await.unwrap();
        assert_eq!((l["items"].as_array().unwrap().len(), l["items"][0]["status"].as_str(), l["items"][0]["title"].as_str()), (1, Some("scheduled"), Some("Halo")));
        assert!(go("posts.delete", json!({"id":i})).await.is_err());
        go("posts.cancel", json!({"id":i})).await.unwrap();
        assert_eq!(go("posts.list", json!({})).await.unwrap()["items"][0]["status"], "cancelled");
        go("posts.delete", json!({"id":i})).await.unwrap();
        assert!(go("posts.list", json!({})).await.unwrap()["items"].as_array().unwrap().is_empty());
        let mut yt = a.clone();
        yt["accounts"] = json!([{"id":"yt:1","platform":"youtube"}]);
        assert!(go("posts.create", yt).await.is_err());
        let mut late = a;
        late["at"] = json!("2020-01-01T00:00:00Z");
        assert!(go("posts.create", late).await.is_err());
    }

    #[tokio::test]
    async fn slot_skips_taken_time() {
        let (db, s, hub) = setup();
        call(&db, &s, &hub, "slots.suggest", &json!({"per_day":1})).await.unwrap();
        let first = call(&db, &s, &hub, "slots.next", &json!({})).await.unwrap()["slot_time"].clone();
        call(&db, &s, &hub, "posts.create", &json!({"text":"a","mode":"schedule","at":first,"key":"k","accounts":[{"id":"fb:1","platform":"facebook"}]})).await.unwrap();
        let second = call(&db, &s, &hub, "slots.next", &json!({})).await.unwrap()["slot_time"].clone();
        assert!(when(&second).unwrap() > when(&first).unwrap());
    }
}
