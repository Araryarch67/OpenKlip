//! Mesin posting sendiri melawan server tiruan: unggahan putus, kuota, token habis, dan jawaban yang hilang.
//! Tidak ada permintaan ke platform sungguhan.

use openklip_core::config::Settings;
use openklip_core::db::{AccountRow, Db, PublicationRow};
use openklip_core::direct::{Hosts, Hub, Poster};
use openklip_core::publish::enqueue;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SIZE: usize = 900_000;

#[derive(Default)]
struct Fake {
    log: Vec<String>,
    yt_sessions: u32,
    yt_bytes: usize,
    yt_quota: bool,
    /// Putuskan sambungan setelah menerima sekian byte.
    yt_cut: Option<usize>,
    /// Terima semuanya tetapi jawabannya hilang.
    yt_lose_answer: bool,
    yt_gone: bool,
    yt_videos: Vec<Value>,
    grant_dead: bool,
    checks: u32,
    fb_bytes: usize,
    fb_finish: u32,
    ig_publish: u32,
    ig_lose_answer: bool,
    feed: u32,
    meta_bodies: Vec<String>,
    yt_body: Value,
    thumbs: Vec<usize>,
    thumb_denied: bool,
    /// Berapa kali videonya masih diproses sesudah unggahannya diterima.
    still: u32,
}

type S = Arc<Mutex<Fake>>;

async fn serve(m: S) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let b = base.clone();
    tokio::spawn(async move {
        loop {
            let (s, _) = l.accept().await.unwrap();
            tokio::spawn(one(s, m.clone(), b.clone()));
        }
    });
    base
}

async fn one(mut s: tokio::net::TcpStream, m: S, base: String) {
    let mut buf = vec![];
    let mut tmp = vec![0u8; 65536];
    let at = loop {
        let n = s.read(&mut tmp).await.unwrap_or(0);
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..at]).to_string();
    let h = |k: &str| head.lines().find_map(|l| l.split_once(": ").filter(|x| x.0.eq_ignore_ascii_case(k)).map(|x| x.1.trim().to_string()));
    let len: usize = h("content-length").and_then(|x| x.parse().ok()).unwrap_or(0);
    let path = head.split(' ').nth(1).unwrap().to_string();
    let cut = if path.starts_with("/sesi") && len > 0 { m.lock().unwrap().yt_cut.take() } else { None };
    while buf.len() < at + len {
        if cut.is_some_and(|c| buf.len() - at >= c) {
            m.lock().unwrap().yt_bytes += buf.len() - at;
            return;
        }
        let n = s.read(&mut tmp).await.unwrap_or(0);
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body = &buf[at..];
    let Some((code, extra, out)) = reply(&mut m.lock().unwrap(), &base, &head, &path, &h, body) else { return };
    let out = out.to_string();
    let _ = s.write_all(format!("HTTP/1.1 {code} X\r\n{extra}Content-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{out}", out.len()).as_bytes()).await;
}

fn reply(m: &mut Fake, base: &str, head: &str, path: &str, h: &dyn Fn(&str) -> Option<String>, body: &[u8]) -> Option<(u16, String, Value)> {
    let method = head.split(' ').next().unwrap();
    let route = path.split('?').next().unwrap();
    m.log.push(format!("{method} {route}"));
    let ok = |v: Value| Some((200, String::new(), v));
    let text = String::from_utf8_lossy(body).to_string();
    if route == "/token" {
        return if m.grant_dead { Some((400, String::new(), json!({"error":"invalid_grant"}))) } else { ok(json!({"access_token":"akses","expires_in":3600})) };
    }
    if route.starts_with("/youtube") || route.starts_with("/upload") || route.starts_with("/sesi") {
        assert_eq!(h("authorization").as_deref(), Some("Bearer akses"), "{path}");
    }
    let video = |m: &mut Fake| {
        m.yt_videos.push(json!({"snippet":{"title":"Judul","publishedAt":chrono::Utc::now().to_rfc3339(),"resourceId":{"videoId":"VID"}}}));
        json!({"id":"VID"})
    };
    match route {
        "/upload/youtube/v3/videos" => {
            if m.yt_quota {
                return Some((403, String::new(), json!({"error":{"errors":[{"reason":"quotaExceeded"}],"message":"habis"}})));
            }
            let v: Value = serde_json::from_slice(body).unwrap();
            assert_eq!((v["snippet"]["title"].as_str(), v["status"]["privacyStatus"].as_str()), (Some("Judul"), Some("unlisted")));
            m.yt_body = v;
            m.yt_sessions += 1;
            m.yt_bytes = 0;
            m.yt_gone = false;
            Some((200, format!("Location: {base}/sesi/{}\r\n", m.yt_sessions), json!({})))
        }
        "/upload/youtube/v3/thumbnails/set" => {
            assert!(path.ends_with("videoId=VID") && h("content-type").as_deref() == Some("image/jpeg"));
            assert!(m.checks > 1 + m.still, "dikirim sebelum videonya selesai diproses");
            m.thumbs.push(body.len());
            if m.thumb_denied { Some((403, String::new(), json!({"error":{"errors":[{"reason":"forbidden"}],"message":"tidak boleh"}}))) } else { ok(json!({})) }
        }
        r if r.starts_with("/sesi") => {
            let range = h("content-range").unwrap_or_default();
            if range.starts_with("bytes */") {
                if m.yt_gone {
                    return Some((404, String::new(), json!({})));
                }
                if m.yt_bytes >= SIZE {
                    return ok(json!({"id":"VID"}));
                }
                let r = if m.yt_bytes > 0 { format!("Range: bytes=0-{}\r\n", m.yt_bytes - 1) } else { String::new() };
                return Some((308, r, json!({})));
            }
            if !range.is_empty() {
                assert_eq!(range, format!("bytes {}-{}/{SIZE}", m.yt_bytes, SIZE - 1));
            }
            m.yt_bytes += body.len();
            assert_eq!(m.yt_bytes, SIZE);
            let v = video(m);
            if m.yt_lose_answer { None } else { ok(v) }
        }
        "/youtube/v3/videos" if path.contains("statistics") => {
            assert!(path.ends_with("id=BARU"), "{path}");
            ok(json!({"items":[{"status":{"privacyStatus":"public"},"contentDetails":{"duration":"PT58S"},"statistics":{"viewCount":"1392"}}]}))
        }
        "/youtube/v3/videos" => {
            m.checks += 1;
            let st = if m.checks == 1 { "uploaded" } else { "processed" };
            let going = m.checks <= 1 + m.still;
            let mut v = json!({"status":{"uploadStatus":st,"privacyStatus":"unlisted"}});
            if path.contains("processingDetails") {
                v["processingDetails"] = json!({"processingStatus":if going { "processing" } else { "succeeded" }});
            }
            ok(json!({"items":[v]}))
        }
        "/youtube/v3/channels" => ok(json!({"items":[{"statistics":{"subscriberCount":"46"},"contentDetails":{"relatedPlaylists":{"uploads":"UU1"}}}]})),
        "/youtube/v3/playlistItems" => ok(json!({"items":m.yt_videos})),
        "/v27.0/1/video_reels" => {
            if text.contains("upload_phase=start") {
                return ok(json!({"video_id":"77"}));
            }
            assert!(text.contains("video_state=PUBLISHED"));
            m.fb_finish += 1;
            ok(json!({"success":true}))
        }
        "/v27.0/77" => ok(json!({"status":{
            "uploading_phase":{"status":if m.fb_bytes >= SIZE { "complete" } else { "in_progress" },"bytes_transfered":m.fb_bytes},
            "processing_phase":{"status":"not_started"},"publishing_phase":{"status":if m.fb_finish > 0 { "complete" } else { "not_started" }}}})),
        "/video-upload/v27.0/77" => {
            assert_eq!(h("authorization").as_deref(), Some("OAuth rahasia"));
            assert_eq!(h("offset").unwrap(), m.fb_bytes.to_string());
            m.fb_bytes += body.len();
            ok(json!({"success":true}))
        }
        "/v27.0/9/media" if method == "POST" => ok(json!({"id":"wadah"})),
        "/v27.0/9/media" => ok(json!({"data":[{"id":"M1","caption":"Judul\n\nIsi\n\n#a #b"}]})),
        "/ig-api-upload/v27.0/wadah" => ok(json!({"success":true})),
        "/v27.0/wadah" => ok(json!({"status_code":if m.ig_publish > 0 { "PUBLISHED" } else { "FINISHED" }})),
        "/v27.0/9/media_publish" => {
            m.ig_publish += 1;
            if m.ig_lose_answer { None } else { ok(json!({"id":"M1"})) }
        }
        "/v27.0/M1" => ok(json!({"permalink":"https://www.instagram.com/reel/x/"})),
        "/v27.0/1/feed" => {
            m.feed += 1;
            m.meta_bodies.push(text);
            None
        }
        _ => panic!("tidak dikenal: {method} {path}"),
    }
}

struct Rig {
    db: Arc<Mutex<Db>>,
    s: Settings,
    hub: Hub,
    fake: S,
    clip: i64,
    _dir: tempfile::TempDir,
}

async fn rig(platforms: &[&str], f: Fake) -> Rig {
    let d = tempfile::tempdir().unwrap();
    // Dipasang sekali untuk seluruh berkas uji ini; isinya sama untuk semua uji.
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let p = std::env::temp_dir().join(format!("openklip-uji-{}.json", std::process::id()));
        std::fs::write(&p, json!({"aplikasi-google":r#"{"id":"x","secret":"y"}"#,"akun-yt:UC1":"segar","akun-fb:1":"rahasia","akun-ig:9":"rahasia"}).to_string()).unwrap();
        // SAFETY: dijalankan sebelum utas uji lain membaca lingkungan ini.
        unsafe { std::env::set_var("OPENKLIP_UJI_RAHASIA", p) };
    });
    let fake = Arc::new(Mutex::new(f));
    let base = serve(fake.clone()).await;
    let mut s = Settings { publishing_enabled: true, youtube_privacy: "unlisted".into(), ..Default::default() };
    let db = Db::open_in_memory().unwrap();
    for (p, a) in [("youtube", "yt:UC1"), ("facebook", "fb:1"), ("instagram", "ig:9")] {
        db.save_account(&AccountRow { id: a.into(), platform: p.into(), name: p.into(), active: true, error: None, followers: None }).unwrap();
        if platforms.contains(&p) {
            s.accounts.insert(p.into(), vec![a.into()]);
        }
    }
    let clip = db.create_clip(None, "auto", None, None, None, "{}").unwrap();
    let file = d.path().join("k.mp4");
    std::fs::write(&file, vec![7u8; SIZE]).unwrap();
    db.set_clip_output(clip, file.to_str().unwrap(), 60.0, "Judul", "Isi", "#a #b").unwrap();
    enqueue(&db, &s, clip).unwrap();
    Rig { db: Arc::new(Mutex::new(db)), s, hub: Hub::new(Hosts::fake(&base)).unwrap(), fake, clip, _dir: d }
}

impl Rig {
    async fn tick(&self) {
        self.db.lock().unwrap().conn.execute("UPDATE publications SET retry_at=NULL", []).unwrap();
        Poster { db: &self.db, settings: &self.s, hub: &self.hub }.tick().await.unwrap();
    }
    fn of(&self, p: &str) -> PublicationRow {
        self.db.lock().unwrap().publications_for_clip(self.clip).unwrap().into_iter().find(|x| x.platform == p).unwrap()
    }
}

#[tokio::test]
async fn all_platforms_publish_once() {
    let r = rig(&["youtube", "facebook", "instagram"], Fake::default()).await;
    for _ in 0..4 {
        r.tick().await;
    }
    for p in ["youtube", "facebook", "instagram"] {
        assert_eq!(r.of(p).status, "published", "{p}: {:?}", r.of(p).last_error);
    }
    assert_eq!(r.of("youtube").post_url.as_deref(), Some("https://www.youtube.com/shorts/VID"));
    assert_eq!(r.of("instagram").post_url.as_deref(), Some("https://www.instagram.com/reel/x/"));
    let n = r.fake.lock().unwrap().log.len();
    r.tick().await;
    let f = r.fake.lock().unwrap();
    assert_eq!((f.log.len(), f.yt_sessions, f.fb_finish, f.ig_publish, f.fb_bytes), (n, 1, 1, 1, SIZE));
}

#[tokio::test]
async fn youtube_resumes_where_it_stopped() {
    let r = rig(&["youtube"], Fake { yt_cut: Some(200_000), ..Default::default() }).await;
    r.tick().await;
    assert_eq!(r.of("youtube").status, "submitting");
    let sent = r.fake.lock().unwrap().yt_bytes;
    assert!(sent > 0 && sent < SIZE);
    r.tick().await;
    assert_eq!(r.of("youtube").platform_post_id.as_deref(), Some("VID"));
    let f = r.fake.lock().unwrap();
    assert_eq!((f.yt_sessions, f.yt_videos.len()), (1, 1));
}

#[tokio::test]
async fn lost_answers_do_not_make_a_second_video() {
    let r = rig(&["youtube", "instagram"], Fake { yt_lose_answer: true, ig_lose_answer: true, ..Default::default() }).await;
    r.tick().await;
    // Sesi unggah juga hilang: videonya harus ditemukan di kanal, bukan diunggah lagi.
    r.fake.lock().unwrap().yt_gone = true;
    for _ in 0..4 {
        r.tick().await;
    }
    assert_eq!(r.of("youtube").status, "published");
    assert_eq!(r.of("instagram").status, "published");
    let f = r.fake.lock().unwrap();
    assert_eq!((f.yt_sessions, f.yt_videos.len(), f.ig_publish), (1, 1, 1));
}

#[tokio::test]
async fn quota_waits_and_dead_token_asks_to_reconnect() {
    let r = rig(&["youtube"], Fake { yt_quota: true, ..Default::default() }).await;
    r.tick().await;
    assert_eq!(r.of("youtube").status, "waiting_quota");
    assert!(r.of("youtube").retry_at.unwrap() > chrono::Utc::now());
    r.fake.lock().unwrap().yt_quota = false;
    r.tick().await;
    assert_eq!(r.of("youtube").status, "submitted");

    let r = rig(&["youtube"], Fake { grant_dead: true, ..Default::default() }).await;
    r.tick().await;
    let a = r.db.lock().unwrap().account("yt:UC1").unwrap().unwrap();
    assert!(!a.active && a.error.unwrap().contains("Sambungkan ulang"));
    assert_eq!(r.of("youtube").status, "queued");
    r.fake.lock().unwrap().grant_dead = false;
    r.db.lock().unwrap().save_account(&AccountRow { id: "yt:UC1".into(), platform: "youtube".into(), name: "x".into(), active: true, error: None, followers: None }).unwrap();
    r.tick().await;
    assert_eq!(r.of("youtube").status, "submitted");
}

#[tokio::test]
async fn uncertain_text_post_is_never_resent_by_itself() {
    let r = rig(&["facebook"], Fake::default()).await;
    {
        let db = r.db.lock().unwrap();
        db.conn.execute("UPDATE clips SET kind='post', plan_json='{\"files\":[]}'", []).unwrap();
    }
    for _ in 0..3 {
        r.tick().await;
    }
    assert_eq!(r.of("facebook").status, "needs_check");
    assert_eq!(r.fake.lock().unwrap().feed, 1);
    let id = r.of("facebook").id;
    assert!(r.db.lock().unwrap().requeue_publication(&id).unwrap());
    r.tick().await;
    assert_eq!(r.fake.lock().unwrap().feed, 2);
}

#[tokio::test]
async fn automatic_posts_stop_when_publishing_is_off() {
    let mut r = rig(&["youtube"], Fake::default()).await;
    r.s.publishing_enabled = false;
    r.tick().await;
    assert!(r.fake.lock().unwrap().log.is_empty());
    r.db.lock().unwrap().conn.execute("UPDATE publications SET by_user=1", []).unwrap();
    r.tick().await;
    assert_eq!(r.of("youtube").status, "submitted");
}

#[tokio::test]
async fn each_automation_has_its_own_channels_and_accounts() {
    let r = rig(&[], Fake::default()).await;
    let db = r.db.lock().unwrap();
    let mut s = r.s.clone();
    let ids: Vec<String> = s.channels.iter().take(2).map(|c| c.id.clone()).collect();
    s.accounts.insert("youtube".into(), vec!["yt:UTAMA".into()]);
    s.automations = serde_json::from_value(json!([
        {"id":"a","name":"Satu","channels":[ids[0]],"accounts":["yt:A"],"enabled":true},
        {"id":"mati","name":"Mati","channels":[ids[0]],"accounts":["yt:A"],"enabled":false},
        {"id":"kosong","name":"Kosong","enabled":true},
        {"id":"b","name":"Dua","channels":[ids[1]],"accounts":["yt:B","ig:9"],"enabled":true}])).unwrap();
    s.validate().unwrap();
    let next = |l: &str| s.next_automation(l, &[], |_| true).unwrap().id.clone();
    assert_eq!([next(""), next("a"), next("b"), next("mati"), next("hilang")], ["a", "b", "a", "b", "a"]);
    // Yang sedang berjalan dilewati, dan tidak pernah dijalankan dua kali.
    assert_eq!(s.next_automation("a", &["b".into()], |_| true).unwrap().id, "a");
    assert!(s.next_automation("", &["a".into(), "b".into()], |_| true).is_none());
    let b = s.for_automation("b");
    assert_eq!(b.channels.iter().filter(|c| c.enabled).map(|c| &c.id).collect::<Vec<_>>(), [&ids[1]]);
    assert_eq!(b.targets()["youtube"], ["yt:B"]);
    assert_eq!(b.targets()["instagram"], ["ig:9"]);
    // Klip dari automation yang sudah dihapus tidak nyasar ke akun lain.
    assert!(s.for_automation("hilang").targets().is_empty());
    let run = db.create_run("auto").unwrap();
    db.conn.execute("UPDATE runs SET automation='b' WHERE id=?1", [run]).unwrap();
    let c = db.create_clip(Some(run), "auto", None, None, None, "{}").unwrap();
    assert_eq!(db.clip_automation(c).unwrap(), "b");
    assert!(!serde_json::to_string(&b).unwrap().contains("\"automation\""));
}

#[tokio::test]
async fn clips_can_go_to_several_accounts_or_take_turns() {
    let mut r = rig(&[], Fake::default()).await;
    let db = r.db.lock().unwrap();
    for (id, on) in [("yt:A", true), ("yt:B", true), ("yt:C", false)] {
        db.save_account(&AccountRow { id: id.into(), platform: "youtube".into(), name: id.into(), active: on, error: None, followers: None }).unwrap();
    }
    let clip = || db.create_clip(None, "auto", None, None, None, "{}").unwrap();
    let got = |c| db.publications_for_clip(c).unwrap().into_iter().map(|p| p.account).collect::<Vec<_>>();
    // Pengaturan lama yang berisi satu teks tetap terbaca.
    let old: Settings = serde_json::from_value(json!({"accounts":{"youtube":"yt:A"}})).unwrap();
    assert_eq!(old.targets()["youtube"], ["yt:A"]);
    r.s.accounts.insert("youtube".into(), vec!["yt:A".into(), "yt:B".into()]);
    let c = clip();
    enqueue(&db, &r.s, c).unwrap();
    enqueue(&db, &r.s, c).unwrap();
    assert_eq!(got(c).len(), 2);
    r.s.account_mode = "giliran".into();
    let l: Vec<String> = (0..4).map(|_| { let c = clip(); enqueue(&db, &r.s, c).unwrap(); enqueue(&db, &r.s, c).unwrap(); let g = got(c); assert_eq!(g.len(), 1); g[0].clone() }).collect();
    assert!(l[0] != l[1] && l[0] == l[2] && l[1] == l[3], "{l:?}");
    let c = clip();
    assert_eq!(openklip_core::publish::enqueue_to(&db, c, &["yt:B".into()]).unwrap(), 1);
    assert_eq!(got(c), ["yt:B"]);
    let c = clip();
    assert!(openklip_core::publish::enqueue_to(&db, c, &["yt:A".into(), "yt:C".into()]).is_err());
    assert!(got(c).is_empty());
}

#[tokio::test]
async fn long_videos_go_to_youtube_as_regular_videos() {
    let mut r = rig(&[], Fake::default()).await;
    for (p, a) in [("youtube", "yt:UC1"), ("facebook", "fb:1"), ("instagram", "ig:9")] {
        r.s.accounts.insert(p.into(), vec![a.into()]);
    }
    {
        let db = r.db.lock().unwrap();
        let c = db.create_clip(None, "long", None, None, None, r#"{"kind":"video","clips":[1,2],"auto":true}"#).unwrap();
        let file = r._dir.path().join("k.mp4");
        db.set_clip_output(c, file.to_str().unwrap(), 640.0, "Judul", "Isi", "#a").unwrap();
        enqueue(&db, &r.s, c).unwrap();
        assert_eq!(db.publications_for_clip(c).unwrap().iter().map(|p| p.platform.clone()).collect::<Vec<_>>(), ["youtube"]);
        r.clip = c;
    }
    for _ in 0..4 {
        r.tick().await;
    }
    assert_eq!(r.of("youtube").status, "published");
    assert_eq!(r.of("youtube").post_url.as_deref(), Some("https://www.youtube.com/watch?v=VID"));
}

#[tokio::test]
async fn own_videos_keep_their_text_and_get_a_thumbnail() {
    for denied in [false, true] {
        let r = rig(&["youtube"], Fake { thumb_denied: denied, ..Default::default() }).await;
        let pic = r._dir.path().join("t.jpg");
        let file = r._dir.path().join("k.mp4");
        std::fs::write(&pic, [1u8; 500]).unwrap();
        r.db.lock().unwrap().conn.execute("UPDATE clips SET kind='post',hashtags=NULL,description='Halo semua #seru',plan_json=?1", [json!({"text":"Halo semua #seru","kind":"video","privacy":"unlisted","kids":true,"thumbnail":pic,"files":[file]}).to_string()]).unwrap();
        for _ in 0..4 {
            r.tick().await;
        }
        let p = r.of("youtube");
        assert_eq!((p.status.as_str(), p.post_url.as_deref()), ("published", Some("https://www.youtube.com/watch?v=VID")), "{:?}", p.last_error);
        let f = r.fake.lock().unwrap();
        // Thumbnail yang ditolak tidak membatalkan videonya dan tidak membuatnya diunggah lagi.
        assert_eq!((f.thumbs.as_slice(), f.yt_sessions, f.yt_videos.len()), (&[500usize][..], 1, 1));
        assert_eq!((f.yt_body["snippet"]["description"].as_str(), f.yt_body["status"]["selfDeclaredMadeForKids"].as_bool()), (Some("Halo semua #seru"), Some(true)));
        assert_eq!(f.yt_body["snippet"]["tags"], json!(["seru"]));
    }
}

#[tokio::test]
async fn shorts_get_their_thumbnail_once_processing_is_done() {
    for denied in [false, true] {
        let r = rig(&["youtube"], Fake { still: 2, thumb_denied: denied, ..Default::default() }).await;
        let pic = r._dir.path().join("t.jpg");
        std::fs::write(&pic, [1u8; 500]).unwrap();
        let poster = || Poster { db: &r.db, settings: &r.s, hub: &r.hub };
        assert!(poster().send_thumbnail(r.clip).await.is_err());
        r.db.lock().unwrap().conn.execute("UPDATE clips SET plan_json=?1", [json!({"thumbnail":pic}).to_string()]).unwrap();
        assert!(poster().send_thumbnail(r.clip).await.unwrap_err().to_string().contains("belum terbit"));
        for _ in 0..3 {
            r.tick().await;
        }
        assert!(r.of("youtube").status != "published" && r.fake.lock().unwrap().thumbs.is_empty());
        for _ in 0..2 {
            r.tick().await;
        }
        let p = r.of("youtube");
        assert_eq!((p.status.as_str(), p.post_url.as_deref()), ("published", Some("https://www.youtube.com/shorts/VID")), "{:?}", p.last_error);
        let sent = || { let f = r.fake.lock().unwrap(); (f.thumbs.len(), f.yt_sessions) };
        assert_eq!(sent(), (1, 1));
        let last: String = r.db.lock().unwrap().conn.query_row("SELECT message FROM publication_events ORDER BY id DESC LIMIT 1", [], |x| x.get(0)).unwrap();
        assert!(last.contains(if denied { "youtube.com/verify" } else { "Thumbnail terpasang" }), "{last}");
        // Yang sudah terbit bisa dipasangi lagi tanpa mengunggah ulang videonya.
        let again = poster().send_thumbnail(r.clip).await;
        assert_eq!(again.is_err(), denied);
        assert_eq!(sent(), (2, 1));
    }
}

#[tokio::test]
async fn progress_shows_while_sending_and_clears_after() {
    let r = rig(&["youtube"], Fake::default()).await;
    assert_eq!(r.hub.uploads(), json!({}));
    let seen = Mutex::new(vec![]);
    let watch = async {
        loop {
            if let Some(n) = r.hub.uploads().as_object().unwrap().values().next() {
                seen.lock().unwrap().push(n.as_u64().unwrap());
            }
            tokio::time::sleep(std::time::Duration::from_micros(50)).await;
        }
    };
    tokio::select! { _ = watch => {}, _ = r.tick() => {} }
    assert!(seen.lock().unwrap().iter().all(|n| *n <= 100) && !seen.lock().unwrap().is_empty());
    assert_eq!(r.hub.uploads(), json!({}));
}

#[tokio::test]
async fn monetization_progress_reads_only_recent_videos() {
    let r = rig(&["youtube"], Fake::default()).await;
    let item = |id: &str, days: i64| json!({"contentDetails":{"videoId":id,"videoPublishedAt":(chrono::Utc::now() - chrono::Duration::days(days)).to_rfc3339()}});
    r.fake.lock().unwrap().yt_videos = vec![item("BARU", 2), item("LAMA", 120)];
    let d = openklip_core::target::measure(&r.hub, "yt:UC1").await.unwrap();
    assert_eq!((d.subscribers, d.shorts, d.shorts_views), (Some(46), 1, 1392));
}
