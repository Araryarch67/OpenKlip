//! Keadaan aplikasi dalam bentuk JSON untuk antarmuka.

use crate::config::Settings;
use crate::db::Db;
use crate::model::*;
use crate::publish::platform_label;
use crate::{analytics, anim};
use anyhow::Result;
use rusqlite::types::ValueRef;
use rusqlite::{Params, Row};
use serde_json::{Map, Value, json};

/// Jalankan kueri dan jadikan tiap baris objek JSON; kolom `*_json` langsung diurai.
pub fn rows(db: &Db, sql: &str, p: impl Params) -> Result<Vec<Value>> {
    let mut st = db.conn.prepare_cached(sql)?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let conv = |r: &Row| -> rusqlite::Result<Value> {
        let mut m = Map::new();
        for (i, n) in names.iter().enumerate() {
            let v = match r.get_ref(i)? {
                ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                ValueRef::Integer(x) => json!(x),
                ValueRef::Real(x) => json!(x),
                ValueRef::Text(t) => {
                    let t = String::from_utf8_lossy(t);
                    if n.ends_with("_json") { serde_json::from_str(&t).unwrap_or(Value::Null) } else { json!(t) }
                }
            };
            m.insert(n.trim_end_matches("_json").to_string(), v);
        }
        Ok(Value::Object(m))
    };
    let out = st.query_map(p, conv)?.collect::<rusqlite::Result<_>>()?;
    Ok(out)
}

fn label(v: &mut Value, f: impl Fn(&str) -> Option<&'static str>) {
    let l = v["status"].as_str().and_then(f).unwrap_or("");
    v["label"] = json!(l);
}

/// Baris automation satu putaran, dari awal.
pub fn flow(db: &Db, cycle: &str) -> Result<Vec<Value>> {
    let mut l = rows(db, "SELECT id,at,step,level,message FROM flow WHERE cycle=?1 ORDER BY id DESC LIMIT 400", [cycle])?;
    l.reverse();
    Ok(l)
}

/// Putaran yang pernah berjalan, terbaru dulu.
pub fn cycles(db: &Db) -> Result<Vec<Value>> {
    rows(db, "SELECT cycle,MIN(at) AS at,MAX(at) AS last_at,SUM(level='salah') AS errors,(SELECT message FROM flow y WHERE y.id=MAX(x.id)) AS message
              FROM flow x GROUP BY cycle ORDER BY MAX(id) DESC LIMIT 40", [])
}

pub fn build(db: &Db, s: &Settings) -> Result<Value> {
    let mut runs = rows(
        db,
        "SELECT r.id,r.kind,r.status,r.reason,r.selected_reason,r.attempts,r.started_at,r.finished_at,x.title AS source_title,x.channel_id
         FROM runs r LEFT JOIN sources x ON x.id=r.selected_source_id ORDER BY r.id DESC LIMIT 30",
        [],
    )?;
    for r in &mut runs {
        label(r, |c| RunStatus::parse(c).map(|x| x.label()));
    }
    let events = match runs.first() {
        Some(r) => rows(db, "SELECT at,status,message FROM run_events WHERE run_id=?1 ORDER BY id DESC LIMIT 12", [r["id"].as_i64()])?,
        None => vec![],
    };
    // Automation putaran yang terakhir bergerak, beserta daftar putaran sebelumnya.
    let cycle: String = db.conn.query_row("SELECT cycle FROM flow ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).unwrap_or_default();
    let flow = json!({"cycle":cycle,"rows":flow(db, &cycle)?});
    let candidates = rows(
        db,
        "SELECT c.run_id,c.source_id,c.channel_id,c.pool,c.decision,c.reason,s.title,s.views,s.likes,s.ended_at
         FROM candidates c LEFT JOIN sources s ON s.id=c.source_id
         WHERE c.run_id=(SELECT MAX(run_id) FROM candidates)
         ORDER BY CASE c.decision WHEN 'selected' THEN 0 WHEN 'rejected' THEN 1 WHEN 'not_tried' THEN 2 ELSE 3 END, c.rank LIMIT 60",
        [],
    )?;
    let mut pubs = rows(
        db,
        "SELECT id,clip_id,platform,account,status,post_url,retry_at,attempts,last_error,confirmed_at,
           (SELECT views FROM metrics m WHERE m.publication_id=publications.id ORDER BY m.id DESC LIMIT 1) AS views
         FROM publications WHERE clip_id IN (SELECT id FROM clips WHERE status<>'imported' ORDER BY id DESC LIMIT 120)",
        [],
    )?;
    let names = db.accounts()?;
    for p in &mut pubs {
        label(p, |c| PublicationStatus::parse(c).map(|x| x.label()));
        p["platform_label"] = json!(platform_label(p["platform"].as_str().unwrap_or("")));
        p["account_name"] = json!(names.iter().find(|a| p["account"] == a.id.as_str()).map(|a| &a.name));
    }
    let mut clips = rows(
        db,
        "SELECT id,kind,gone,automation,source_id,channel_id,status,output_path,duration_s,title,description,hashtags,error,created_at,seo_json,
           doc_json IS NOT NULL AS editable,
           (kind='long' OR json_extract(plan_json,'$.kind')='video' OR COALESCE(json_extract(doc_json,'$.w')>json_extract(doc_json,'$.h'),0) OR COALESCE(duration_s,0)>180.5) IS TRUE AS regular,
           json_extract(plan_json,'$.segments') AS segments_json, json_extract(plan_json,'$.hook') AS hook,
           json_extract(plan_json,'$.thumbnail') AS thumbnail, json_extract(plan_json,'$.thumbnails') AS thumbnails_json,
           json_extract(plan_json,'$.brief.name') AS brief, json_extract(plan_json,'$.brief_checks') AS brief_checks_json,
           (SELECT message FROM clip_events e WHERE e.clip_id=clips.id ORDER BY e.id DESC LIMIT 1) AS note
         FROM clips WHERE status<>'imported' AND ((kind<>'post' AND gone=0) OR id IN (SELECT clip_id FROM publications)) ORDER BY id DESC LIMIT 120",
        [],
    )?;
    let revisions = rows(db, "SELECT id,clip_id,at,by,status,note,reply FROM revisions ORDER BY id DESC LIMIT 200", [])?;
    for c in &mut clips {
        label(c, |x| ClipStatus::parse(x).map(|x| x.label()));
        let id = c["id"].clone();
        c["revisions"] = revisions.iter().filter(|r| r["clip_id"] == id).cloned().collect();
        c["publications"] = pubs.iter().filter(|p| p["clip_id"] == id).cloned().map(|mut p| {
            if c["regular"] == 1 && p["platform"] == "youtube" {
                p["platform_label"] = json!("YouTube");
            }
            p
        }).collect();
    }
    let (posts, clips): (Vec<Value>, Vec<Value>) = clips.into_iter().partition(|c| c["kind"] == "post" || c["gone"] == 1);
    let animations = rows(db, "SELECT id,idea,style,scenes,status,script_json,clip_id,error,created_at FROM animations ORDER BY id DESC LIMIT 20", [])?;
    let designs = rows(db, "SELECT id,title,thumb,template,updated_at FROM designs ORDER BY updated_at DESC LIMIT 60", [])?;
    let channels = rows(
        db,
        "SELECT c.id,c.last_scan_at,c.last_scan_error,c.last_turn_at,(SELECT COUNT(*) FROM sources s WHERE s.channel_id=c.id) AS sources FROM channels c",
        [],
    )?;
    let news = if s.news { rows(db, "SELECT id,at,good,title,body,tip,clip_id FROM news WHERE seen=0 ORDER BY id DESC LIMIT 10", [])? } else { vec![] };
    let imported = rows(db, "SELECT COUNT(*) AS n FROM source_usage WHERE origin='import'", [])?;
    let (summary, patterns) = analytics::summarize(&db.metric_rows()?, s.analytics_min_sample as usize);
    Ok(json!({
        "runs": runs, "flow": flow, "events": events, "candidates": candidates, "clips": clips, "posts": posts, "accounts": db.accounts()?, "animations": animations, "designs": designs,
        "channels": channels, "briefs": crate::brief::all(db), "moments": crate::momen::view(db), "news": news, "imported": imported[0]["n"],
        "analytics": {"summary": summary, "patterns": patterns, "min_sample": s.analytics_min_sample},
        "settings": s,
    }))
}

/// Daftar gaya animasi untuk pemilih; tidak berubah selama aplikasi berjalan.
pub fn styles() -> Value {
    anim::STYLES
        .iter()
        .map(|s| json!({"id":s.id,"name":s.name,"desc":s.desc,"guide":s.guide,"custom":s.scene_kit,
            "spec":serde_json::from_str::<Value>(s.spec).unwrap_or_default()}))
        .collect()
}

/// Pilihan efek untuk panel editor.
pub fn catalog() -> Value {
    use crate::{fx, photo};
    let two = |l: &[(&str, &str)]| -> Value { l.iter().map(|x| json!({"id":x.0,"name":x.1})).collect() };
    let three = |l: &[(&str, &str, &str)]| -> Value { l.iter().map(|x| json!({"id":x.0,"name":x.1})).collect() };
    json!({
        "fonts": crate::paths::data_dir().join("fonts"), "icon": crate::paths::data_dir().join("openklip.png"),
        "looks": three(fx::LOOKS), "effects": three(fx::EFFECTS), "motions": two(fx::MOTIONS), "eqs": three(fx::EQS), "characters": three(crate::sound::CHARACTERS), "bands": crate::sound::BANDS,
        "louds": crate::sound::LOUDS.iter().map(|x| json!({"id":x.0,"name":x.1})).collect::<Vec<_>>(),
        "grade": crate::grade::Grade::default(), "second": crate::grade::Second::default(), "scopes": two(crate::grade::SCOPES), "grade_shader": crate::paths::data_dir().join("fonts").join("warna.frag.qsb"),
        "hsl_bands": crate::grade::BANDS.iter().map(|x| json!({"name":x.0,"hue":x.1,"color":x.2})).collect::<Vec<_>>(),
        "transitions": two(fx::TRANSITIONS), "photo_looks": two(photo::LOOKS),
        "shapes": fx::SHAPES.iter().map(|x| json!({"id":x.0,"name":x.1,"aspect":x.2})).collect::<Vec<_>>(),
        "fx": fx::Fx::default(), "audio_fx": fx::AudioFx::default(), "adjust": photo::Adjust::default(),
        "emoji": crate::emoji::PICKS.chars().map(String::from).collect::<Vec<_>>(), "blends": two(fx::BLENDS), "ramps": fx::RAMPS.iter().map(|x| json!({"id":x.0,"name":x.1,"points":x.2})).collect::<Vec<_>>(), "gif_fps": fx::GIF_FPS,
        "edge_anims": crate::motion::EDGE_ANIMS.iter().map(|x| json!({"id":x.0,"name":x.1,"d":x.2,"back":x.3})).collect::<Vec<_>>(),
        "loop_anims": crate::motion::LOOP_ANIMS.iter().map(|x| json!({"id":x.0,"name":x.1,"d":x.2,"period":x.3,"spin":x.4})).collect::<Vec<_>>(),
        "anims": crate::motion::Anims::default(), "blend_shader": crate::paths::data_dir().join("fonts").join("campur.frag.qsb"),
        "text_anims": two(crate::letters::ANIMS), "text_templates": crate::letters::templates(),
        "text_style": crate::editor::TextStyle::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_from_empty_and_filled_db() {
        let db = Db::open_in_memory().unwrap();
        let s = Settings::default();
        assert_eq!(build(&db, &s).unwrap()["runs"], json!([]));
        let r = db.create_run("auto").unwrap();
        let c = db.create_clip(Some(r), "auto", None, None, None, r#"{"hook":"Hai","segments":[{"start":1,"end":2,"role":"setup"}]}"#).unwrap();
        db.ensure_publication(c, "youtube", "a").unwrap();
        let v = build(&db, &s).unwrap();
        assert_eq!(v["runs"][0]["label"], "Memindai");
        assert_eq!(v["clips"][0]["segments"][0]["start"], 1);
        assert_eq!(v["clips"][0]["publications"][0]["platform_label"], "YouTube Shorts");
        assert!(v["clips"][0]["publications"][0]["account"].is_string());
        assert_eq!(styles().as_array().unwrap().len(), anim::STYLES.len());
    }
}
