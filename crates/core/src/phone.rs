//! Remote dari HP: halaman web kecil yang dilayani OpenKlip di jaringan rumah.
//!
//! Mati secara bawaan. HP masuk dengan PIN sekali pakai dari kode QR, lalu memegang token acak yang
//! hanya hash-nya disimpan. Hanya alamat jaringan pribadi (dan Tailscale) yang dilayani, dan hanya
//! perintah di `ALLOWED` yang diteruskan; pengaturan, akun, dan berkas tidak bisa disentuh dari sini.

use crate::engine::Engine;
use anyhow::{Context, Result, ensure};
use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path as UrlPath, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Json, Response};
use axum::routing::{get, post};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Weak};
use tower::ServiceExt;

const PORT: u16 = 8756;
const PIN_MINUTES: i64 = 10;
const TRIES: u32 = 5;
/// Kunci di tabel state: daftar HP yang boleh masuk.
const DEVICES: &str = "phone_devices";
const ALLOWED: &[&str] = &["run.now", "run.stop", "run.pause", "clip.revise", "clip.revise_undo", "clip.copy", "clip.post", "flow.get"];

pub struct Phone {
    port: u16,
    pin: String,
    until: DateTime<Utc>,
    wrong: u32,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn new_pin() -> String {
    // Enam angka dari sumber acak UUID v4.
    format!("{:06}", uuid::Uuid::new_v4().as_u128() % 1_000_000)
}

fn hash(t: &str) -> String {
    Sha256::digest(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Jaringan rumah, komputer sendiri, atau Tailscale (100.64.0.0/10).
pub fn private(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => v.is_private() || v.is_loopback() || v.is_link_local() || (v.octets()[0] == 100 && v.octets()[1] & 0xc0 == 64),
        IpAddr::V6(v) => v.is_loopback() || v.segments()[0] & 0xfe00 == 0xfc00 || v.segments()[0] & 0xffc0 == 0xfe80,
    }
}

/// Alamat komputer ini yang mungkin terjangkau HP. Menyambungkan soket UDP tidak mengirim apa pun.
fn addresses() -> Vec<Ipv4Addr> {
    let mut l = vec![];
    for to in ["192.0.2.1:9", "192.168.0.1:9", "192.168.1.1:9", "10.0.0.1:9", "100.100.100.100:9"] {
        if let Ok(u) = UdpSocket::bind("0.0.0.0:0")
            && u.connect(to).is_ok()
            && let Ok(SocketAddr::V4(a)) = u.local_addr()
            && private((*a.ip()).into())
            && !a.ip().is_loopback()
            && !l.contains(a.ip())
        {
            l.push(*a.ip());
        }
    }
    l
}

/// Nyalakan server. Port tetap supaya halaman yang disimpan di HP tidak berubah alamat.
pub async fn start(e: &Arc<Engine>) -> Result<Phone> {
    let l = match tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await.context("tidak bisa membuka pintu untuk HP")?,
    };
    let port = l.local_addr()?.port();
    let app = router(Arc::downgrade(e)).into_make_service_with_connect_info::<SocketAddr>();
    let task = tokio::spawn(async move {
        let _ = axum::serve(l, app).await;
    });
    Ok(Phone { port, pin: new_pin(), until: Utc::now() + chrono::Duration::minutes(PIN_MINUTES), wrong: 0, task })
}

impl Phone {
    fn fresh(&mut self) {
        self.pin = new_pin();
        self.wrong = 0;
        self.until = Utc::now() + chrono::Duration::minutes(PIN_MINUTES);
    }

    /// Yang ditampilkan di Pengaturan. PIN lama diganti sendiri.
    pub fn info(&mut self) -> Value {
        if Utc::now() >= self.until {
            self.fresh();
        }
        let urls: Vec<String> = addresses().iter().map(|i| format!("http://{i}:{}", self.port)).collect();
        // PIN di bagian # tidak pernah ikut terkirim dalam permintaan atau tercatat di log.
        let qr = urls.first().and_then(|u| qrcode::QrCode::new(format!("{u}/#{}", self.pin)).ok()).map(|q| {
            let n = q.width();
            let c = q.to_colors();
            c.chunks(n).map(|r| r.iter().map(|x| if *x == qrcode::Color::Dark { '1' } else { '0' }).collect::<String>()).collect::<Vec<_>>()
        });
        json!({"on":true,"urls":urls,"pin":self.pin,"until":self.until,"qr":qr})
    }

    fn try_pin(&mut self, pin: &str) -> bool {
        if Utc::now() >= self.until || self.wrong >= TRIES {
            self.fresh();
            return false;
        }
        let ok = hash(pin) == hash(&self.pin);
        if ok {
            self.fresh(); // sekali pakai
        } else {
            self.wrong += 1;
        }
        ok
    }
}

pub fn devices(e: &Engine) -> Vec<Value> {
    e.db().get_state(DEVICES).ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn forget(e: &Engine) -> Result<()> {
    e.db().set_state(DEVICES, "[]")
}

fn token(h: &HeaderMap) -> Option<&str> {
    h.get(header::COOKIE)?.to_str().ok()?.split(';').find_map(|c| c.trim().strip_prefix("openklip="))
}

type App = Weak<Engine>;

fn router(e: App) -> Router {
    let inside = Router::new()
        .route("/data", get(data))
        .route("/perintah", post(command))
        .route("/video/{id}", get(video))
        .layer(middleware::from_fn_with_state(e.clone(), signed_in));
    Router::new().route("/", get(page)).route("/huruf.ttf", get(|| async { ([(header::CONTENT_TYPE, "font/ttf")], &include_bytes!("../assets/SpaceGrotesk-Regular.ttf")[..]) })).route("/masuk", post(login)).merge(inside).layer(DefaultBodyLimit::max(32 << 10)).layer(middleware::from_fn_with_state(e.clone(), gate)).with_state(e)
}

fn no(code: StatusCode, m: &str) -> Response {
    (code, Json(json!({"error":m}))).into_response()
}

/// Berlaku untuk semua alamat: pengirim harus dari jaringan pribadi, dan `Host` harus alamat IP
/// (atau nama Tailscale) supaya situs lain tidak bisa menumpang lewat DNS.
async fn gate(State(e): State<App>, ConnectInfo(from): ConnectInfo<SocketAddr>, r: Request, next: Next) -> Response {
    let host = r.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |x| x.0);
    let host_ok = name.parse::<IpAddr>().is_ok_and(private) || name.ends_with(".ts.net");
    let on = e.upgrade().is_some_and(|e| e.phone_on());
    if !on || !host_ok || !private(from.ip()) {
        return no(StatusCode::FORBIDDEN, "tidak diizinkan");
    }
    // Formulir dari situs lain tidak bisa mengirim header ini.
    if r.method() == axum::http::Method::POST && !r.headers().contains_key("x-openklip") {
        return no(StatusCode::FORBIDDEN, "tidak diizinkan");
    }
    let mut out = next.run(r).await;
    let h = out.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' data:"));
    out
}

async fn signed_in(State(e): State<App>, r: Request, next: Next) -> Response {
    let ok = e.upgrade().zip(token(r.headers()).map(hash)).is_some_and(|(e, t)| devices(&e).iter().any(|d| d["hash"] == t));
    if ok { next.run(r).await } else { no(StatusCode::UNAUTHORIZED, "masuk dulu dengan PIN") }
}

async fn page() -> Html<&'static str> {
    Html(include_str!("../assets/hp.html"))
}

fn device_name(agent: &str) -> &'static str {
    [("iPhone", "iPhone"), ("iPad", "iPad"), ("Android", "HP Android"), ("Windows", "Windows"), ("Macintosh", "Mac"), ("Linux", "Linux")].iter().find(|(k, _)| agent.contains(k)).map_or("Perangkat lain", |x| x.1)
}

async fn login(State(e): State<App>, h: HeaderMap, Json(v): Json<Value>) -> Response {
    let Some(e) = e.upgrade() else { return no(StatusCode::SERVICE_UNAVAILABLE, "OpenKlip ditutup") };
    if !e.phone_pin(|p| p.try_pin(v["pin"].as_str().unwrap_or(""))) {
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        return no(StatusCode::UNAUTHORIZED, "PIN salah atau sudah kedaluwarsa. Lihat PIN terbaru di OpenKlip");
    }
    let t = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let mut l = devices(&e);
    l.push(json!({"hash":hash(&t),"name":device_name(h.get(header::USER_AGENT).and_then(|a| a.to_str().ok()).unwrap_or("")),"at":Utc::now()}));
    let skip = l.len().saturating_sub(10);
    let saved = e.db().set_state(DEVICES, &json!(l[skip..]).to_string());
    if saved.is_err() {
        return no(StatusCode::INTERNAL_SERVER_ERROR, "tidak bisa menyimpan");
    }
    ([(header::SET_COOKIE, format!("openklip={t}; HttpOnly; SameSite=Strict; Path=/; Max-Age=31536000"))], Json(json!({"ok":true}))).into_response()
}

/// Hanya yang dipakai halaman HP. Folder, pengaturan lain, dan kredensial tidak ikut.
fn view(v: &Value) -> Value {
    let pick = |o: &Value, keys: &[&str]| keys.iter().map(|k| (k.to_string(), o[*k].clone())).collect::<serde_json::Map<_, _>>();
    let clips: Vec<Value> = v["clips"].as_array().into_iter().flatten().take(40).map(|c| {
        let mut m = pick(c, &["id", "kind", "status", "label", "title", "description", "hashtags", "duration_s", "created_at", "editable", "error"]);
        m.insert("video".into(), json!(c["output_path"].as_str().is_some_and(|p| !p.is_empty())));
        m.insert("revisions".into(), c["revisions"].as_array().into_iter().flatten().take(3).map(|r| Value::Object(pick(r, &["note", "reply", "status", "by"]))).collect());
        m.insert("publications".into(), c["publications"].as_array().into_iter().flatten().map(|p| Value::Object(pick(p, &["platform", "status", "label", "account_name", "url"]))).collect());
        Value::Object(m)
    }).collect();
    json!({"clips":clips,"job":v["job"],"paused":v["paused"],"next_run":v["next_run"],"learning":v["learning"],
        "accounts":v["accounts"].as_array().into_iter().flatten().map(|a| Value::Object(pick(a, &["id", "platform", "name"]))).collect::<Vec<_>>(),
        "automations":v["settings"]["automations"].as_array().into_iter().flatten().filter(|a| a["enabled"] != false).map(|a| Value::Object(pick(a, &["id", "name"]))).collect::<Vec<_>>(),
        "schedule":v["settings"]["schedule_enabled"],"publishing":v["settings"]["publishing_enabled"],
        "notices":v["notices"].as_array().into_iter().flatten().rev().take(3).cloned().collect::<Vec<_>>()})
}

async fn data(State(e): State<App>) -> Response {
    let r = tokio::task::spawn_blocking(move || e.upgrade().context("OpenKlip ditutup")?.snapshot()).await;
    match r {
        Ok(Ok(v)) => Json(view(&v)).into_response(),
        _ => no(StatusCode::INTERNAL_SERVER_ERROR, "keadaan OpenKlip tidak terbaca"),
    }
}

fn allowed(name: &str) -> Result<()> {
    ensure!(ALLOWED.contains(&name), "perintah ini hanya bisa dari komputer");
    Ok(())
}

async fn command(State(e): State<App>, Json(v): Json<Value>) -> Response {
    let r = tokio::task::spawn_blocking(move || {
        let name = v["name"].as_str().unwrap_or("");
        allowed(name)?;
        crate::remote::run(&e.upgrade().context("OpenKlip ditutup")?, name, v["args"].clone())
    }).await;
    match r {
        Ok(Ok(v)) => Json(json!({"ok":v})).into_response(),
        Ok(Err(x)) => no(StatusCode::BAD_REQUEST, &format!("{x:#}")),
        Err(_) => no(StatusCode::INTERNAL_SERVER_ERROR, "perintah gagal"),
    }
}

/// Hanya video keluaran klip, dicari lewat nomornya; alamat berkas tidak pernah datang dari HP.
async fn video(State(e): State<App>, UrlPath(id): UrlPath<i64>, r: Request) -> Response {
    let p = e.upgrade().and_then(|e| e.db().clip(id).ok().flatten()).and_then(|c| c.output_path).filter(|p| !p.is_empty());
    let Some(p) = p else { return no(StatusCode::NOT_FOUND, "video tidak ada") };
    match tower_http::services::ServeFile::new(p).oneshot(r).await {
        Ok(r) => r.map(Body::new),
        Err(x) => match x {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_networks() {
        for i in ["192.168.1.7", "10.1.2.3", "172.20.0.4", "127.0.0.1", "100.101.2.3", "::1", "::ffff:192.168.0.9", "fd00::1"] {
            assert!(private(i.parse().unwrap()), "{i}");
        }
        for i in ["8.8.8.8", "100.20.0.1", "172.33.0.1", "2001:4860::1", "::ffff:8.8.8.8"] {
            assert!(!private(i.parse().unwrap()), "{i}");
        }
    }

    #[tokio::test]
    async fn pin_works_once_and_guessing_is_useless() {
        let mut p = Phone { port: 1, pin: "123456".into(), until: Utc::now() + chrono::Duration::minutes(1), wrong: 0, task: tokio::spawn(async {}) };
        assert!(p.try_pin("123456"));
        assert!(!p.try_pin("123456") || p.pin == "123456");
        p.pin = "111111".into();
        p.wrong = 0;
        for _ in 0..TRIES {
            assert!(!p.try_pin("000000"));
        }
        assert!(!p.try_pin("111111"));
        p.pin = "222222".into();
        p.until = Utc::now();
        assert!(!p.try_pin("222222"));
    }

    #[test]
    fn phone_never_sees_paths_or_settings() {
        let v = view(&json!({"clips":[{"id":1,"title":"A","output_path":"/home/x/a.mp4","source_path":"/home/x"}],"settings":{"output_dir":"/home/x","automations":[{"id":"a","name":"Satu","channels":["rahasia"],"enabled":true}]},"accounts":[{"id":"yt:1","name":"Ch","extra":"/home/x"}]}));
        assert!(!v.to_string().contains("/home/x") && !v.to_string().contains("rahasia"));
        assert_eq!(v["clips"][0]["video"], true);
        assert!(allowed("clip.post").is_ok());
        for c in ["settings.save", "clip.delete", "tools.install", "accounts.connect", "clip.manual", "phone.info"] {
            assert!(allowed(c).is_err(), "{c}");
        }
    }
}
