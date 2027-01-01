//! Uji menyeluruh dengan media sintetis: pemilihan → klip sungguhan → antrean ke OpenPost tiruan.
//! Butuh ffmpeg. Render FilmCraft diuji bila `filmcraft-cli` tersedia.

use openklip_core::config::Settings;
use openklip_core::db::Db;
use openklip_core::discovery::{Discovery, FixtureData};
use openklip_core::model::*;
use openklip_core::openpost::OpenPost;
use openklip_core::pipeline::{self, Ctx, ManualRequest, Outcome};
use openklip_core::publish::{Publisher, enqueue};
use openklip_core::{media, render, timeline};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn make_media(dir: &Path, id: &str, secs: u32) {
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc2=s=1280x720:r=30:d={secs}"), "-f", "lavfi", "-i"])
        .arg(format!("sine=f=300:d={secs}"))
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-shortest"])
        .arg(dir.join(format!("{id}.mp4")))
        .status()
        .unwrap();
    assert!(ok.success());
    let ts = |t: f64| format!("00:{:02}:{:06.3}", (t / 60.0) as u32, t % 60.0);
    let mut v = String::from("WEBVTT\n\n");
    let mut t = 0.0;
    let mut i = 0;
    while t + 2.5 < secs as f64 {
        let line = if i % 9 == 8 { "akhirnya menang juga gila!" } else { "oke kita coba jalan ke sana dulu" };
        v += &format!("{} --> {}\n{line}\n\n", ts(t), ts(t + 2.5));
        t += if i % 9 == 8 { 4.0 } else { 2.8 };
        i += 1;
    }
    std::fs::write(dir.join(format!("{id}.id.vtt")), v).unwrap();
}

fn settings(root: &Path) -> Settings {
    let mut s = Settings {
        ai_planner: false,
        publishing_enabled: false,
        output_dir: root.join("hasil"),
        work_dir: root.join("kerja"),
        media_library_dir: root.join("media"),
        renderer: "bawaan".into(),
        posting_engine: "openpost".into(),
        openpost_workspace_id: "w1".into(),
        ..Settings::default()
    };
    s.openpost_accounts = [("youtube", "yt"), ("facebook", "fb"), ("instagram", "ig")].map(|(a, b)| (a.into(), b.into())).into();
    std::fs::create_dir_all(&s.media_library_dir).unwrap();
    s
}

fn fixture() -> FixtureData {
    let e = |id: &str, ch: &str, title: &str, views: i64, ended: &str| {
        json!({"id":id,"channel_id":ch,"title":title,"views":views,"likes":null,"ended_at":ended,"duration_s":7200.0,
            "live_status":"was_live","has_transcript":true,"verified":true,"list_index":0})
    };
    serde_json::from_value(json!({"now":"2026-12-29T12:00:00Z","entries":[
        e("baru2","windah","Main horor","10".parse().unwrap(),"2026-12-28T10:00:00Z"),
        e("baru1","luthfi","Ngobrol santai",5,"2026-12-29T10:00:00Z"),
        e("arsip1","deankt","Turnamen besar",9000,"2025-01-01T10:00:00Z"),
        e("coc1","ciduk","Jawab pertanyaan penonton",99,"2026-12-29T11:00:00Z")]}))
    .unwrap()
}

fn ctx(root: &Path) -> Ctx {
    // Data aplikasi milik pengguna tidak boleh tersentuh; modelnya diunduh sekali ke folder uji.
    static HOME: std::sync::Once = std::sync::Once::new();
    HOME.call_once(|| unsafe { std::env::set_var("OPENKLIP_HOME", Path::new(env!("CARGO_TARGET_TMPDIR")).join("e2e-data")) });
    let settings = settings(root);
    let db = Db::open(&root.join("t.db")).unwrap();
    db.save_settings(&settings).unwrap();
    Ctx { db: Arc::new(Mutex::new(db)), settings, discovery: Discovery::Fixture(fixture()), shared: Default::default() }
}

#[tokio::test]
async fn run_picks_newest_with_media_then_archive_then_exhausts() {
    let d = tempfile::tempdir().unwrap();
    let c = ctx(d.path());
    let (recent, archive, skipped) = {
        assert_eq!(pipeline::run_auto(&c, "manual").await.unwrap(), Outcome::Exhausted);
        pipeline::candidates(&c).unwrap()
    };
    assert_eq!(recent.iter().map(|x| x.entry.id.as_str()).collect::<Vec<_>>(), ["baru1", "baru2"]);
    assert_eq!(archive[0].entry.id, "arsip1");
    assert!(skipped.iter().any(|x| x.entry.id == "coc1"));

    make_media(&c.settings.media_library_dir, "baru2", 90);
    make_media(&c.settings.media_library_dir, "arsip1", 90);
    let mut picked = vec![];
    for _ in 0..2 {
        let Outcome::Clip(id) = pipeline::run_auto(&c, "auto").await.unwrap() else { panic!("tanpa klip") };
        let clip = c.db.lock().unwrap().clip(id).unwrap().unwrap();
        assert_eq!(clip.status, ClipStatus::Ready.code());
        let i = render::probe(&c.settings, Path::new(clip.output_path.as_deref().unwrap())).await.unwrap();
        assert_eq!((i.width, i.height, i.video_codec.as_str(), i.audio_codec.as_deref()), (1080, 1920, "h264", Some("aac")));
        assert!((30.0..=103.0).contains(&i.duration), "{}", i.duration);
        assert!(c.db.lock().unwrap().clip_doc(id).unwrap().is_some());
        // Shorts juga punya thumbnail, bentuknya tegak.
        let plan: serde_json::Value = serde_json::from_str(clip.plan_json.as_deref().unwrap()).unwrap();
        assert_eq!(plan["thumbnails"].as_array().map(|l| l.len()), Some(3), "{}", plan["thumbnails"]);
        assert_eq!(image::image_dimensions(plan["thumbnail"].as_str().unwrap()).unwrap(), (1080, 1920));
        // Posting belum aktif: tidak ada tugas publikasi.
        assert!(c.db.lock().unwrap().publications_for_clip(id).unwrap().is_empty());
        picked.push(clip.source_id.unwrap());
    }
    assert_eq!(picked, ["baru2", "arsip1"]);
    assert_eq!(pipeline::run_auto(&c, "auto").await.unwrap(), Outcome::Exhausted);
}

#[tokio::test]
async fn own_transcript_replaces_missing_youtube_subtitles() {
    let d = tempfile::tempdir().unwrap();
    let c = ctx(d.path());
    {
        let db = c.db.lock().unwrap();
        for e in fixture().entries {
            db.upsert_source(&SourceEntry { has_transcript: Some(false), ..e.entry }).unwrap();
        }
    }
    let ids = |c: &Ctx| pipeline::candidates(c).unwrap().0.iter().map(|x| x.entry.id.clone()).collect::<Vec<_>>();
    assert!(ids(&c).is_empty());
    std::fs::write(c.settings.media_library_dir.join("baru1.srt"), "1\n00:00:01,000 --> 00:00:02,000\nhalo\n").unwrap();
    assert_eq!(ids(&c), ["baru1"]);
}

#[tokio::test]
async fn pasted_link_becomes_a_clip_but_never_posts_itself() {
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    c.settings.publishing_enabled = true;
    make_media(&c.settings.media_library_dir, "bebas", 90);
    let id = pipeline::from_url(&c, "bebas", None).await.unwrap();
    let near = pipeline::from_url(&c, "bebas", Some(60.0)).await.unwrap();
    let db = c.db.lock().unwrap();
    let k = db.clip(id).unwrap().unwrap();
    assert_eq!((k.kind.as_str(), k.status.as_str()), ("url", ClipStatus::Ready.code()));
    assert!(Path::new(k.output_path.as_deref().unwrap()).is_file());
    assert!(db.publications_for_clip(id).unwrap().is_empty());
    let p: timeline::Plan = serde_json::from_str(db.clip(near).unwrap().unwrap().plan_json.as_deref().unwrap()).unwrap();
    let (a, b) = p.span().unwrap();
    assert!(a <= 60.0 && b >= 60.0, "{a} {b}");
    // Pencarian otomatis tidak memakai video yang sama lagi, dan setelah diminta klipnya bisa diantrekan.
    assert!(db.usage_records().unwrap().iter().any(|u| u.source_id == "bebas"));
    assert!(!enqueue(&db, &c.settings, id).unwrap().is_empty());
}

#[tokio::test]
async fn clip_for_a_campaign_follows_its_brief() {
    use openklip_core::brief::{Brief, Check};
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    make_media(&c.settings.media_library_dir, "bebas", 90);
    let b = Brief {
        name: "Kopi Senja".into(), min: 25.0, max: 45.0, ratio: "1:1".into(), texts: vec!["Kopi Senja x OpenKlip".into()], caption: vec!["Cek link di bio".into()],
        hashtags: vec!["#KopiSenja".into()], mentions: vec!["@kopi.senja".into()], rules: vec!["Jangan ada logo lain".into()], ..Default::default()
    };
    let b = openklip_core::brief::save(&c.db.lock().unwrap(), b).unwrap();
    c.settings = b.settings(&c.settings);
    let id = pipeline::from_url(&c, "bebas", None).await.unwrap();
    let db = c.db.lock().unwrap();
    let k = db.clip(id).unwrap().unwrap();
    let checks = |db: &openklip_core::db::Db| -> Vec<Check> {
        serde_json::from_str(&db.conn.query_row("SELECT json_extract(plan_json,'$.brief_checks') FROM clips WHERE id=?1", [id], |r| r.get::<_, String>(0)).unwrap()).unwrap()
    };
    let l = checks(&db);
    assert!(l.len() == 7 && l.iter().all(|x| x.ok == Some(true) || x.label == "Jangan ada logo lain" && x.ok.is_none()), "{l:?}");
    let info = render::probe(&c.settings, Path::new(k.output_path.as_deref().unwrap())).await;
    let info = info.unwrap();
    assert!((info.width, info.height) == (1080, 1080) && (25.0..=45.05).contains(&info.duration), "{info:?}");
    // Mengubah teks langsung diperiksa ulang.
    db.set_clip_copy(id, "Judul", "Tanpa apa-apa", "#lain").unwrap();
    assert_eq!(checks(&db).iter().filter(|x| x.ok == Some(false)).count(), 3);
}

#[tokio::test]
async fn one_video_gives_several_moments_and_only_the_picked_ones_become_clips() {
    use openklip_core::momen;
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    c.settings.publishing_enabled = true;
    make_media(&c.settings.media_library_dir, "bebas", 260);
    let n = momen::find(&c, "bebas", 3).await.unwrap();
    assert_eq!(n, 3);
    {
        let db = c.db.lock().unwrap();
        assert!(db.clip(1).unwrap().is_none());
        assert!(momen::pick(&db, &c.settings, &[9]).is_err());
        assert!(momen::pick(&db, &Settings { keep_clips: 2, ..c.settings.clone() }, &[]).is_err());
        assert_eq!(momen::pick(&db, &c.settings, &[1, 3]).unwrap(), [1, 3]);
    }
    assert_eq!(momen::make(&c, &[1, 3]).await.unwrap(), (2, 0));
    {
        let db = c.db.lock().unwrap();
        let v = momen::view(&db);
        assert_eq!(v["items"].as_array().unwrap().iter().map(|m| m["clip"].as_i64()).collect::<Vec<_>>(), [Some(1), None, Some(2)]);
        for id in [1, 2] {
            let k = db.clip(id).unwrap().unwrap();
            assert_eq!(k.status, ClipStatus::Ready.code());
            assert!(Path::new(k.output_path.as_deref().unwrap()).is_file() && db.publications_for_clip(id).unwrap().is_empty());
        }
        assert_eq!(momen::pick(&db, &c.settings, &[]).unwrap(), [2]);
    }
    // Pencarian berikutnya tidak menawarkan bagian yang sudah jadi klip.
    let before: Vec<(f64, f64)> = [1, 2].iter().map(|i| serde_json::from_str::<timeline::Plan>(c.db.lock().unwrap().clip(*i).unwrap().unwrap().plan_json.as_deref().unwrap()).unwrap().span().unwrap()).collect();
    momen::find(&c, "bebas", 5).await.unwrap();
    for m in momen::view(&c.db.lock().unwrap())["items"].as_array().unwrap() {
        let (a, b) = (m["start"].as_f64().unwrap(), m["end"].as_f64().unwrap());
        assert!(before.iter().all(|x| b.min(x.1) - a.max(x.0) <= 2.0));
    }
}

#[cfg(unix)]
#[tokio::test]
async fn ai_finds_several_moments_and_repairs_only_the_wrong_one() {
    use openklip_core::momen;
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    let ai = d.path().join("ai");
    std::fs::write(&ai, FAKE_AI).unwrap();
    std::fs::set_permissions(&ai, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(d.path().join("mode"), "siap").unwrap();
    openklip_core::anim::retry();
    (c.settings.ai_planner, c.settings.ai_tool, c.settings.claude_path) = (true, "claude".into(), ai.to_string_lossy().into_owned());
    make_media(&c.settings.media_library_dir, "bebas", 260);
    let n = momen::find(&c, "bebas", 5).await;
    assert_eq!(n.unwrap(), 2, "{:?}", notes(&c));
    let v = momen::view(&c.db.lock().unwrap());
    assert_eq!((v["items"][0]["title"].as_str(), v["items"][0]["score"].as_u64(), v["items"][1]["score"].as_u64()), (Some("Pintu keluar ketemu juga"), Some(95), Some(80)));
}

#[tokio::test]
async fn manual_clip_is_export_only() {
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    c.settings.publishing_enabled = true;
    let lib = c.settings.media_library_dir.clone();
    make_media(&lib, "lokal", 80);
    let req = |at| ManualRequest { path: lib.join("lokal.mp4"), at, transcript: None, hook: "Lihat ini!".into(), title: "Uji".into() };
    let id = pipeline::manual(&c, &req(40.0)).await.unwrap();
    let db = c.db.lock().unwrap();
    assert_eq!(db.clip(id).unwrap().unwrap().status, ClipStatus::Exported.code());
    assert!(db.publications_for_clip(id).unwrap().is_empty());
    drop(db);
    assert!(pipeline::manual(&c, &req(500.0)).await.is_err());
}

#[tokio::test]
async fn interrupted_clip_resumes_after_restart() {
    let d = tempfile::tempdir().unwrap();
    let c = ctx(d.path());
    make_media(&c.settings.media_library_dir, "baru1", 80);
    let (run, lost, clip) = {
        let db = c.db.lock().unwrap();
        for e in fixture().entries {
            db.upsert_source(&e.entry).unwrap();
        }
        let t = media::load_transcript(&c.settings.media_library_dir.join("baru1.id.vtt")).unwrap();
        let p = timeline::heuristic_plan(&t, Some(80.0), &timeline::Limits::from_settings(&c.settings), None).unwrap();
        let (run, lost) = (db.create_run("auto").unwrap(), db.create_run("auto").unwrap());
        let clip = db.create_clip(Some(run), "auto", Some("baru1"), Some("luthfi"), None, &serde_json::to_string(&p).unwrap()).unwrap();
        db.set_clip_status(clip, ClipStatus::Rendering, "x").unwrap();
        (run, lost, clip)
    };
    assert_eq!(pipeline::recover(&c).await.unwrap(), [clip]);
    let db = c.db.lock().unwrap();
    let k = db.clip(clip).unwrap().unwrap();
    assert_eq!((k.status.as_str(), k.title.as_deref()), ("ready", Some("Ngobrol santai")));
    // Tanpa AI hanya template dan subtitle: tidak ada teks yang menetap sepanjang klip.
    let doc: openklip_core::editor::Doc = serde_json::from_str(&db.conn.query_row("SELECT doc_json FROM clips WHERE id=?1", [clip], |r| r.get::<_, String>(0)).unwrap()).unwrap();
    let long: Vec<&str> = doc.text.iter().filter(|t| t.dur >= 15.0).map(|t| t.text.as_str()).collect();
    assert_eq!(long, ["OPENKLIP"]);
    assert!(doc.text.len() > 4);
    if let Ok(to) = std::env::var("OPENKLIP_UJI_SIMPAN") {
        std::fs::copy(k.output_path.unwrap(), to).unwrap();
    }
    let st = |id: i64| db.conn.query_row("SELECT status FROM runs WHERE id=?1", [id], |r| r.get::<_, String>(0)).unwrap();
    assert_eq!((st(run).as_str(), st(lost).as_str()), ("clip_ready", "interrupted"));
}

#[tokio::test]
async fn filmcraft_renders_same_document() {
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    c.settings.renderer = "filmcraft".into();
    if !render::filmcraft_available(&c.settings).await {
        eprintln!("filmcraft-cli tidak ada, dilewati");
        return;
    }
    let lib = c.settings.media_library_dir.clone();
    make_media(&lib, "lokal", 60);
    let id = pipeline::manual(&c, &ManualRequest { path: lib.join("lokal.mp4"), at: 30.0, transcript: None, hook: "Tunggu reaksinya!".into(), title: "Uji FilmCraft".into() })
        .await
        .unwrap();
    let clip = c.db.lock().unwrap().clip(id).unwrap().unwrap();
    if let Ok(keep) = std::env::var("OPENKLIP_KEEP") {
        std::fs::copy(clip.output_path.unwrap(), Path::new(&keep).join("filmcraft.mp4")).unwrap();
    }
}

// ---------- OpenPost tiruan ----------

#[derive(Default)]
struct Mock {
    log: Vec<String>,
    /// kunci idempoten → indeks publikasi
    keys: std::collections::HashMap<String, usize>,
    pubs: Vec<Value>,
    fb_quota_hits: u32,
}

async fn serve(m: Arc<Mutex<Mock>>) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let b2 = base.clone();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let (m, base) = (m.clone(), b2.clone());
            tokio::spawn(async move {
                let mut buf = vec![];
                let mut tmp = vec![0u8; 65536];
                let (head, len, at) = loop {
                    let n = s.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let h = String::from_utf8_lossy(&buf[..i]).to_string();
                        let len = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|x| x.trim().parse::<usize>().unwrap())).unwrap_or(0);
                        break (h, len, i + 4);
                    }
                };
                while buf.len() < at + len {
                    let n = s.read(&mut tmp).await.unwrap();
                    buf.extend_from_slice(&tmp[..n]);
                }
                let first = head.lines().next().unwrap().to_string();
                let key = head.lines().find_map(|l| l.split_once(": ").filter(|x| x.0.eq_ignore_ascii_case("idempotency-key")).map(|x| x.1.to_string()));
                let body: Value = serde_json::from_slice(&buf[at..]).unwrap_or(Value::Null);
                assert!(head.to_lowercase().contains("authorization: bearer rahasia"), "{first}");
                let (code, out) = reply(&mut m.lock().unwrap(), &base, &first, key, body);
                let out = out.to_string();
                let _ = s.write_all(format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{out}", out.len()).as_bytes()).await;
            });
        }
    });
    base
}

fn reply(m: &mut Mock, base: &str, first: &str, key: Option<String>, body: Value) -> (u16, Value) {
    let mut p = first.split(' ');
    let (method, path) = (p.next().unwrap(), p.next().unwrap());
    m.log.push(format!("{method} {path}"));
    if path.ends_with("/upload-session") {
        return (200, json!({"media_id":"m1","upload":{"mode":"single","method":"PUT","url":format!("{base}/up")},"complete_url":"/api/v1/media/m1/complete"}));
    }
    if path == "/up" || path.ends_with("/complete") {
        return (200, json!({}));
    }
    if method == "POST" && path == "/api/v1/publications" {
        let i = *m.keys.entry(key.unwrap()).or_insert_with(|| {
            m.pubs.push(json!({"id":format!("p{}", m.pubs.len()),"revision":1,"status":"ready",
                "renditions":[{"account":body["renditions"][0]["social_account_id"],"status":"ready"}]}));
            m.pubs.len() - 1
        });
        return (201, m.pubs[i].clone());
    }
    let id = path.split('/').nth(4).unwrap();
    let i: usize = id[1..].parse().unwrap();
    let quota = m.pubs[i]["renditions"][0]["account"] == "fb";
    if path.ends_with("/publish-now") || path.ends_with("/retry") {
        let r = if quota && m.fb_quota_hits == 0 {
            m.fb_quota_hits += 1;
            json!({"account":"fb","status":"failed","error_code":"rate_limit","error_http_status":429,"error_message":"kuota habis","error_retryable":true,"delivery":{"recovery_action":"retry"}})
        } else {
            json!({"account":m.pubs[i]["renditions"][0]["account"],"status":"published","external_url":format!("https://contoh.id/{id}"),"external_id":id})
        };
        m.pubs[i]["renditions"][0] = r;
        return (202, json!({}));
    }
    (200, m.pubs[i].clone())
}

#[tokio::test]
async fn publications_are_independent_and_never_resent() {
    let d = tempfile::tempdir().unwrap();
    let c = ctx(d.path());
    let mock = Arc::new(Mutex::new(Mock::default()));
    let base = serve(mock.clone()).await;
    let clip = {
        let db = c.db.lock().unwrap();
        let id = db.create_clip(None, "auto", None, None, None, "{}").unwrap();
        let f = d.path().join("k.mp4");
        std::fs::write(&f, vec![1u8; 200_000]).unwrap();
        db.set_clip_output(id, f.to_str().unwrap(), 60.0, "Judul", "Isi", "#a #b").unwrap();
        assert_eq!(enqueue(&db, &c.settings, id).unwrap().len(), 3);
        assert_eq!(enqueue(&db, &c.settings, id).unwrap().len(), 3);
        assert_eq!(db.publications_for_clip(id).unwrap().len(), 3);
        id
    };
    let api = OpenPost::new(&base, Some("rahasia".into())).unwrap();
    let p = Publisher { db: &c.db, settings: &c.settings, api: &api };
    let skip_wait = || c.db.lock().unwrap().conn.execute("UPDATE publications SET retry_at=NULL", []).unwrap();
    let status = |pf: &str| c.db.lock().unwrap().publications_for_clip(clip).unwrap().into_iter().find(|p| p.platform == pf).unwrap();

    assert!(p.tick().await.unwrap().is_empty());
    skip_wait();
    let mut done = p.tick().await.unwrap();
    assert_eq!(done.len(), 2);
    assert_eq!(status("facebook").status, "waiting_quota");
    assert!(status("facebook").retry_at.is_some());
    // Belum waktunya: tidak ada permintaan baru.
    let n = mock.lock().unwrap().log.len();
    p.tick().await.unwrap();
    assert_eq!(mock.lock().unwrap().log.len(), n);
    skip_wait();
    p.tick().await.unwrap();
    skip_wait();
    done.extend(p.tick().await.unwrap());
    assert_eq!(done.len(), 3);
    assert_eq!(status("facebook").status, "published");
    assert!(status("youtube").post_url.unwrap().starts_with("https://contoh.id/"));

    let db = c.db.lock().unwrap();
    for x in &done {
        assert!(db.claim_notification(&x.id).unwrap());
        assert!(!db.claim_notification(&x.id).unwrap());
        assert!(!db.requeue_publication(&x.id).unwrap());
    }
    drop(db);
    let n = mock.lock().unwrap().log.len();
    skip_wait();
    p.tick().await.unwrap();
    let m = mock.lock().unwrap();
    assert_eq!(m.log.len(), n);
    assert_eq!(m.log.iter().filter(|l| l.ends_with("/upload-session")).count(), 1);
    assert_eq!(m.log.iter().filter(|l| l.ends_with("/publish-now")).count(), 3);
}

#[tokio::test]
async fn long_video_is_made_by_itself_and_reaches_its_length() {
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    (c.settings.long_every, c.settings.long_minutes, c.settings.publishing_enabled) = (2, 3, true);
    for id in ["baru2", "arsip1"] {
        make_media(&c.settings.media_library_dir, id, 200);
    }
    let long = |c: &Ctx| c.db.lock().unwrap().conn.query_row("SELECT id FROM clips WHERE kind='long'", [], |r| r.get::<_, i64>(0)).ok();
    assert!(matches!(pipeline::run_auto(&c, "auto").await.unwrap(), Outcome::Clip(_)));
    assert!(long(&c).is_none());
    assert!(matches!(pipeline::run_auto(&c, "auto").await.unwrap(), Outcome::Clip(_)));
    let id = long(&c).expect("video panjang tidak dibuat");
    let db = c.db.lock().unwrap();
    let r = db.clip(id).unwrap().unwrap();
    assert_eq!(r.status, ClipStatus::Queued.code(), "{:?}", r.output_path);
    assert_eq!(db.publications_for_clip(id).unwrap().iter().map(|p| p.platform.as_str()).collect::<Vec<_>>(), ["youtube"]);
    drop(db);
    let i = render::probe(&c.settings, Path::new(r.output_path.as_deref().unwrap())).await.unwrap();
    assert_eq!((i.width, i.height), (1920, 1080));
    assert!(i.duration >= 180.0 && i.duration < 260.0, "{}", i.duration);
    // Video biasa selalu punya thumbnail yang ikut diposting.
    let plan: serde_json::Value = serde_json::from_str(r.plan_json.as_deref().unwrap()).unwrap();
    assert_eq!(plan["thumbnails"].as_array().map(|l| l.len()), Some(3), "{}", plan["thumbnails"]);
    let t = image::image_dimensions(plan["thumbnail"].as_str().unwrap()).unwrap();
    assert_eq!(t, (1280, 720));
}

#[tokio::test]
async fn two_automations_run_together_without_sharing_a_live() {
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    for id in ["baru2", "arsip1"] {
        make_media(&c.settings.media_library_dir, id, 90);
    }
    // Dua automation dengan channel yang persis sama, jadi keduanya mengincar live yang sama.
    let all: Vec<String> = c.settings.channels.iter().map(|x| x.id.clone()).collect();
    c.settings.automations = serde_json::from_value(serde_json::json!([
        {"id":"a","name":"Satu","channels":all,"enabled":true}, {"id":"b","name":"Dua","channels":all,"enabled":true}])).unwrap();
    let of = |id: &str| Ctx { db: c.db.clone(), settings: c.settings.for_automation(id), discovery: Discovery::Fixture(fixture()), shared: c.shared.clone() };
    let (a, b) = (of("a"), of("b"));
    let (x, y) = tokio::join!(pipeline::run_auto(&a, "auto"), pipeline::run_auto(&b, "auto"));
    let (Outcome::Clip(x), Outcome::Clip(y)) = (x.unwrap(), y.unwrap()) else { panic!("tanpa klip") };
    let db = c.db.lock().unwrap();
    let mut src: Vec<String> = [x, y].iter().map(|k| db.clip(*k).unwrap().unwrap().source_id.unwrap()).collect();
    src.sort();
    assert_eq!(src, ["arsip1", "baru2"]);
    assert_eq!((db.clip_automation(x).unwrap().as_str(), db.clip_automation(y).unwrap().as_str()), ("a", "b"));
    assert!([x, y].iter().all(|k| db.clip(*k).unwrap().unwrap().status == ClipStatus::Ready.code()));
    // Menghentikan satu automation tidak menyentuh pekerjaan automation lain.
    let runs = ["a", "b"].map(|w| {
        let r = db.create_run("auto").unwrap();
        db.conn.execute("UPDATE runs SET automation=?2 WHERE id=?1", rusqlite::params![r, w]).unwrap();
        r
    });
    drop(db);
    pipeline::mark_stopped(&c.db, Some("a")).unwrap();
    assert_eq!(c.db.lock().unwrap().unfinished_runs().unwrap().iter().map(|r| r.0).collect::<Vec<_>>(), [runs[1]]);
}

/// Pengganti program Claude: menjawab rencana, lalu mengedit lewat server MCP klip yang asli.
const FAKE_AI: &str = r##"#!/usr/bin/env python3
import json, os, subprocess, sys
a = sys.argv[1:]
if a == ["--version"]:
    print("1.0"); sys.exit()
mode = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "mode")).read()
ask = sys.stdin.read()
edit = "--mcp-config" in a
if mode == "habis" or mode == "rencana" and edit:
    print(json.dumps({"is_error": True, "result": "You've hit your weekly limit · resets Jan 2, 11pm (Asia/Jakarta)"})); sys.exit()
if not edit:
    seg = lambda x, y, r: {"start": x, "end": y, "role": r}
    if "Pilih sampai" in ask:
        one = lambda o, **k: {"score": 80, "why": "Lucu", "hook": "Kok muter ke situ lagi?", "title": "Tersesat di jalan yang sama terus", "description": "Mencari jalan.", "hashtags": ["#a"], "hook_style": "langsung", "teaser_start": 0, "teaser_end": 0, "hook_frame_at": o + 30,
            "segments": [seg(o, o + 14, "setup"), seg(o + 14, o + 30.8, "action"), seg(o + 30.8, o + 44.8, "resolution"), seg(o + 44.8, o + 51.3, "reaction")], **k}
        fixed = "belum bisa dipakai" in ask
        late = one(105.6, score=95, title="Pintu keluar ketemu juga" if fixed else "", hook="Ini beneran pintunya?")
        print(json.dumps({"structured_output": {"moments": [late] if fixed else [one(0), one(5.6, hook="Lain", title="Lain lagi"), late]}})); sys.exit()
    print(json.dumps({"structured_output": {"found": True, "reason": "", "hook": "Jalan ini kok buntu terus?", "title": "Windah tersesat di jalan yang itu-itu saja", "description": "Percobaan ke sekian mencari jalan keluar.",
        "hashtags": ["#windah"], "hook_style": "langsung", "teaser_start": 0, "teaser_end": 0, "hook_frame_at": 30,
        "segments": [seg(0, 14, "setup"), seg(14, 30.8, "action"), seg(30.8, 44.8, "resolution"), seg(44.8, 51.3, "reaction")]}})); sys.exit()
c = json.load(open(a[a.index("--mcp-config") + 1]))["mcpServers"]["klip"]
p = subprocess.Popen([c["command"], *c["args"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
n = 0
def rpc(m, q):
    global n
    n += 1
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": m, "params": q}) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())["result"]
def tool(k, q):
    r = rpc("tools/call", {"name": k, "arguments": q})
    return r.get("isError", False), r["content"]
rpc("initialize", {"protocolVersion": "2025-03-26"})
assert {t["name"] for t in rpc("tools/list", {})["tools"]} == {"klip_timeline", "klip_edit", "klip_gambar", "klip_pilihan", "klip_selesai"}
line = json.loads(tool("klip_timeline", {})[1][0]["text"])
v = line["video"][0]["id"]
assert tool("openklip_jalankan", {"perintah": "clip.post"})[0]
bad, r = tool("klip_edit", {"langkah": [{"perintah": "editor.set", "argumen": {"id": v, "props": {"zoom": 1.9}}}, {"perintah": "editor.text", "argumen": {"t": 5}}]})
assert not bad, r
bad, img = tool("klip_gambar", {"detik": [2, 20]})
assert not bad and all(i["type"] == "image" for i in img), str(img)[:500]
good = {"hook": "Muter lagi ke jalan yang sama?", "title": "Windah muter terus di jalan yang sama malam itu", "description": "Windah mencoba jalan ke sana berkali-kali sampai akhirnya menang.", "hashtags": ["#windah", "#horor", "#gaming"], "catatan": "Zoom di awal"}
assert tool("klip_selesai", {**good, "hook": "Lihat sampai akhir, reaksinya nggak ketebak!"})[0]
bad, r = tool("klip_selesai", good)
assert not bad, r
p.stdin.close()
print(json.dumps({"is_error": False, "result": "selesai"}))
"##;

fn notes(c: &Ctx) -> Vec<String> {
    let db = c.db.lock().unwrap();
    let mut q = db.conn.prepare("SELECT step||': '||message FROM flow ORDER BY id DESC LIMIT 20").unwrap();
    q.query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect()
}

#[cfg(unix)]
#[tokio::test]
async fn ai_edits_the_clip_and_nothing_generic_is_made_without_it() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    let ai = d.path().join("ai");
    std::fs::write(&ai, FAKE_AI).unwrap();
    std::fs::set_permissions(&ai, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mode = |m: &str| {
        std::fs::write(d.path().join("mode"), m).unwrap();
        openklip_core::anim::retry();
    };
    (c.settings.ai_planner, c.settings.ai_tool, c.settings.claude_path) = (true, "claude".into(), ai.to_string_lossy().into_owned());
    make_media(&c.settings.media_library_dir, "baru2", 90);

    // Kuota habis: menunggu, tidak ada klip dengan teks bawaan.
    mode("habis");
    for _ in 0..2 {
        assert!(matches!(pipeline::run_auto(&c, "auto").await.unwrap(), Outcome::Waiting(w) if w.contains("Kuota Claude")));
    }
    assert!(c.db.lock().unwrap().clip(1).unwrap().is_none());

    // Kuota habis di tengah: rencananya disimpan, klipnya menunggu.
    mode("rencana");
    let r = pipeline::run_auto(&c, "auto").await.unwrap();
    assert!(matches!(r, Outcome::Waiting(_)), "{r:?} {:?}", notes(&c));
    assert_eq!(c.db.lock().unwrap().clip(1).unwrap().unwrap().status, ClipStatus::Waiting.code());

    // AI kembali: klip yang sama diselesaikan, diedit lewat MCP.
    mode("siap");
    let r = pipeline::run_auto(&c, "auto").await;
    assert!(matches!(r, Ok(Outcome::Clip(1))), "{r:?} {:?}", notes(&c));
    let log = notes(&c);
    let title = "Windah muter terus di jalan yang sama malam itu";
    {
        let db = c.db.lock().unwrap();
        let k = db.clip(1).unwrap().unwrap();
        assert_eq!((k.status.as_str(), k.title.as_deref()), (ClipStatus::Ready.code(), Some(title)), "{log:?}");
        let doc: serde_json::Value = serde_json::from_str(&db.conn.query_row("SELECT doc_json FROM clips WHERE id=1", [], |r| r.get::<_, String>(0)).unwrap()).unwrap();
        assert_eq!(doc["video"][0]["zoom"], 1.9);
        assert!(doc.to_string().contains("MUTER LAGI"));

        // Klip lama dengan kalimat bawaan yang masih antre dibuat ulang.
        let old = "Lihat sampai akhir, reaksinya nggak ketebak!";
        let mut p: serde_json::Value = serde_json::from_str(k.plan_json.as_deref().unwrap()).unwrap();
        p["hook"] = old.into();
        db.conn.execute("UPDATE clips SET status='queued', title=?1, plan_json=?2 WHERE id=1", rusqlite::params![format!("{old} — Main horor"), p.to_string()]).unwrap();
        db.ensure_publication(1, "youtube", "yt").unwrap();
    }
    assert_eq!(pipeline::run_auto(&c, "auto").await.unwrap(), Outcome::Clip(1));
    let db = c.db.lock().unwrap();
    assert_eq!(db.clip(1).unwrap().unwrap().title.as_deref(), Some(title));
    assert_eq!(db.publications_for_clip(1).unwrap().len(), 1);
}

/// Agent dari luar memilih sendiri potongannya; tidak ada AI lain yang ikut mengubahnya.
#[tokio::test]
async fn outside_agent_makes_a_clip_from_its_own_cut() {
    use openklip_core::agent;
    let d = tempfile::tempdir().unwrap();
    let mut c = ctx(d.path());
    make_media(&c.settings.media_library_dir, "baru1", 90);
    pipeline::run_auto(&Ctx { settings: openklip_core::config::Settings { max_attempts_per_run: 0, ..c.settings.clone() }, db: c.db.clone(), discovery: Discovery::Fixture(fixture()), shared: c.shared.clone() }, "auto").await.unwrap();
    // AI lain menyala tapi rusak: bila dipanggil, klipnya tidak akan jadi.
    c.settings.ai_planner = true;
    c.settings.claude_path = "/tidak/ada".into();
    let l = agent::footage(&c, &json!({"channel":"luthfi"})).unwrap();
    assert_eq!(l["footage"][0]["source"], "baru1");
    let (t, listen) = agent::transcript(&c, &json!({"source":"baru1"})).await.unwrap();
    assert!(listen.is_none() && t["lines"].as_str().unwrap().contains("menang") && !t["loud_moments"].as_array().unwrap().is_empty());

    let seg = |a: f64, b: f64, r: &str| json!({"start":a,"end":b,"role":r});
    let mut a = json!({"source":"baru1","segments":[seg(0.0, 14.0, "setup"), seg(14.0, 30.8, "action"), seg(30.8, 44.8, "resolution")],
        "hook":"Lihat sampai akhir!","title":"Luthfi muter terus di jalan yang sama","description":"Mencoba jalan ke sana berkali-kali.","hashtags":["#luthfi"]});
    let e = agent::create(&c, &a).await.unwrap_err().to_string();
    assert!(e.contains("Reaksi") && e.contains("hook"), "{e}");
    a["segments"].as_array_mut().unwrap().push(seg(44.8, 51.3, "reaction"));
    a["hook"] = json!("Kok balik ke sini lagi?");
    let (clip, run, r) = agent::create(&c, &a).await.unwrap();
    assert_eq!(r["clip"], clip);
    // Live yang sedang dikerjakan tidak bisa diambil dua kali.
    a["hook"] = json!("Jalan buntu yang aneh banget");
    a["title"] = json!("Percobaan kelima mencari pintu keluar");
    assert!(agent::create(&c, &a).await.is_err());
    agent::make(&c, clip, run).await.unwrap();
    let db = c.db.lock().unwrap();
    let k = db.clip(clip).unwrap().unwrap();
    assert_eq!((k.status.as_str(), k.title.as_deref()), ("ready", Some("Luthfi muter terus di jalan yang sama")));
    assert!(db.publications_for_clip(clip).unwrap().is_empty());
    assert!(db.clip_doc(clip).unwrap().unwrap().text.iter().any(|t| t.text.to_lowercase().contains("balik")));
}
