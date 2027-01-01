//! Dua akun Google dengan kunci berbeda, melawan Google tiruan. Kunci akun pertama tidak boleh tertukar atau hilang.

use openklip_core::direct::{Hosts, Hub, find_google_file};
use serde_json::json;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Mencatat isi tiap permintaan token. Kode `A` milik channel UCA, selain itu UCB.
async fn google(log: Arc<Mutex<Vec<String>>>) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let (mut b, mut t) = (vec![], [0u8; 8192]);
            loop {
                let n = s.read(&mut t).await.unwrap();
                b.extend_from_slice(&t[..n]);
                let x = String::from_utf8_lossy(&b).to_lowercase();
                let want = x.split("content-length: ").nth(1).and_then(|v| v.split("\r\n").next()?.parse().ok()).unwrap_or(0);
                if n == 0 || x.split_once("\r\n\r\n").is_some_and(|(_, y)| y.len() >= want) {
                    break;
                }
            }
            let x = String::from_utf8_lossy(&b).to_string();
            let who = if x.contains("code=A") || x.contains("Bearer A") || x.contains("bearer A") { "A" } else { "B" };
            let out = if x.starts_with("POST /token") {
                log.lock().unwrap().push(x.split("\r\n\r\n").nth(1).unwrap().to_string());
                json!({"access_token":who,"refresh_token":format!("segar-{who}"),"expires_in":3600,"scope":"https://www.googleapis.com/auth/youtube.upload"})
            } else {
                json!({"items":[{"id":format!("UC{who}"),"snippet":{"title":who},"statistics":{"subscriberCount":"1"}}]})
            }.to_string();
            let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{out}", out.len()).as_bytes()).await;
        }
    });
    base
}

async fn login(h: &Hub, like: Option<&str>, code: &str) -> (String, String) {
    let l = h.begin("youtube", like).await.unwrap();
    let url = l.url.clone();
    let get = |k: &str| url.split(&format!("{k}=")).nth(1).unwrap().split('&').next().unwrap().to_string();
    let port = get("redirect_uri").rsplit("%3A").next().unwrap().to_string();
    let (state, code) = (get("state"), code.to_string());
    let visit = tokio::spawn(async move {
        let mut s = tokio::net::TcpStream::connect(format!("127.0.0.1:{port}")).await.unwrap();
        s.write_all(format!("GET /?state={state}&code={code} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.unwrap();
        let _ = s.read(&mut [0u8; 512]).await;
    });
    let a = h.finish(l).await.unwrap();
    visit.await.unwrap();
    (a[0].id.clone(), get("client_id"))
}

#[tokio::test]
async fn each_google_account_keeps_its_own_key() {
    let d = tempfile::tempdir().unwrap();
    let secrets = d.path().join("rahasia.json");
    let client = |n: &str| json!({"installed":{"client_id":format!("{n}.apps.googleusercontent.com"),"client_secret":"s"}}).to_string();
    // Seperti pemakai versi lama: akun UCA tersambung, kuncinya masih yang bersama.
    std::fs::write(&secrets, json!({"aplikasi-google":r#"{"id":"satu.apps.googleusercontent.com","secret":"s"}"#,"akun-yt:UCA":"segar-A"}).to_string()).unwrap();
    // SAFETY: satu-satunya uji di berkas ini, dijalankan sebelum utas lain ada.
    unsafe { std::env::set_var("OPENKLIP_UJI_RAHASIA", &secrets) };
    let log = Arc::new(Mutex::new(vec![]));
    let base = google(log.clone()).await;
    let hub = || Hub::new(Hosts::fake(&base)).unwrap();
    let (h, a) = (hub(), vec!["yt:UCA".to_string()]);

    let one = d.path().join("client_secret_1.json");
    std::fs::write(&one, client("satu")).unwrap();
    let used = h.google_used(&a).await.unwrap();
    assert_eq!(used, ["satu.apps.googleusercontent.com"]);
    assert!(find_google_file(d.path(), &used).is_none(), "kunci lama jangan ditawarkan untuk akun baru");
    assert!(h.set_google_app(&one, &a, true).await.unwrap_err().to_string().contains("sudah tersambung"));
    let two = d.path().join("client_secret_2.json");
    std::fs::write(&two, client("dua")).unwrap();
    assert_eq!(find_google_file(d.path(), &used), Some(two.clone()));
    h.set_google_app(&two, &a, true).await.unwrap();
    // Berhenti sebelum masuk: kunci barunya belum dipakai siapa pun, jadi boleh dipilih lagi.
    h.set_google_app(&two, &a, true).await.unwrap();
    assert_eq!(login(&h, None, "B").await, ("yt:UCB".into(), "dua.apps.googleusercontent.com".into()));

    // Aplikasi dibuka ulang: tiap akun memperbarui tokennya dengan kuncinya sendiri.
    let h = hub();
    log.lock().unwrap().clear();
    h.youtube("yt:UCA", "x").await.unwrap();
    h.youtube("yt:UCB", "x").await.unwrap();
    let l = log.lock().unwrap().clone();
    assert!(l[0].contains("client_id=satu") && l[0].contains("segar-A"), "{l:?}");
    assert!(l[1].contains("client_id=dua") && l[1].contains("segar-B"), "{l:?}");

    // Menyambung ulang akun lama memakai kunci lamanya, bukan yang terakhir dipasang.
    assert_eq!(login(&h, Some("yt:UCA"), "A").await, ("yt:UCA".into(), "satu.apps.googleusercontent.com".into()));
    h.forget("yt:UCB").await.unwrap();
    let left = std::fs::read_to_string(&secrets).unwrap();
    assert!(!left.contains("UCB") && left.contains("kunci-yt:UCA"), "{left}");
}
