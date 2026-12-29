//! Klien REST OpenPost (https://github.com/getopenpost/openpost): masuk lewat browser, akun, unggah
//! media, publikasi, dan analitik. Semua operasi tulis memakai `Idempotency-Key`.

use chrono::{DateTime, Utc};
use reqwest::{Client, Method, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// Hasil di sisi server tidak diketahui (koneksi putus, waktu habis).
    #[error("koneksi ke OpenPost gagal: {0}")]
    Transport(String),
    #[error("OpenPost {status}: {message}")]
    Http { status: u16, message: String, retry_after: Option<i64> },
    #[error("{0}")]
    Other(String),
}

impl From<reqwest::Error> for ApiError {
    fn from(e: reqwest::Error) -> Self {
        ApiError::Transport(e.without_url().to_string())
    }
}

type R<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub platform: String,
    #[serde(rename = "account_username", default)]
    pub username: String,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub messaging_only: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub can_edit: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceLogin {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub expires_in: u64,
    pub interval: u64,
}

pub enum LoginPoll {
    Pending,
    Approved(String),
    Denied,
    Expired,
}

/// Status satu tujuan pada publikasi OpenPost.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Remote {
    pub revision: i64,
    /// draft, ready, scheduled, publishing, published, failed
    pub status: String,
    pub url: Option<String>,
    pub post_id: Option<String>,
    pub error: Option<String>,
    pub error_code: Option<String>,
    pub http_status: Option<i64>,
    pub retryable: bool,
    pub retry_at: Option<DateTime<Utc>>,
    /// none, retry, reconcile, manual_resolution
    pub recovery: String,
}

pub struct NewPublication<'a> {
    pub workspace_id: &'a str,
    pub account_id: &'a str,
    pub platform: &'a str,
    pub media_id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub hashtags: &'a [String],
    pub youtube_privacy: &'a str,
    pub youtube_category: &'a str,
}

pub struct OpenPost {
    http: Client,
    base: Url,
    token: Option<String>,
}

pub fn is_local(u: &Url) -> bool {
    matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

/// Alamat harus HTTPS, kecuali instance di komputer ini, supaya token tidak lewat jaringan tanpa enkripsi.
pub fn parse_base(raw: &str) -> R<Url> {
    let raw = raw.trim().trim_end_matches('/');
    let raw = if raw.contains("://") { raw.to_string() } else { format!("https://{raw}") };
    let u = Url::parse(&raw).map_err(|_| ApiError::Other("alamat OpenPost tidak valid".into()))?;
    if u.scheme() != "https" && !(u.scheme() == "http" && is_local(&u)) {
        return Err(ApiError::Other("alamat OpenPost harus https:// (atau http://localhost)".into()));
    }
    Ok(u)
}

fn opt(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

impl OpenPost {
    pub fn new(base: &str, token: Option<String>) -> R<Self> {
        let http = Client::builder()
            .user_agent(concat!("OpenKlip/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(OpenPost { http, base: parse_base(base)?, token })
    }

    fn resolve(&self, path: &str) -> R<Url> {
        self.base.join(path).map_err(|_| ApiError::Other(format!("alamat tidak valid: {path}")))
    }

    async fn send(&self, m: Method, path: &str, body: Option<Value>, key: Option<&str>) -> R<(StatusCode, Option<i64>, Value)> {
        let mut r = self.http.request(m, self.resolve(path)?).timeout(Duration::from_secs(60));
        if let Some(t) = &self.token {
            r = r.bearer_auth(t);
        }
        if let Some(k) = key {
            r = r.header("Idempotency-Key", k);
        }
        if let Some(b) = body {
            r = r.json(&b);
        }
        check(r.send().await?).await
    }

    async fn get(&self, path: &str) -> R<Value> {
        Ok(self.send(Method::GET, path, None, None).await?.2)
    }

    async fn post(&self, path: &str, body: Value, key: Option<&str>) -> R<Value> {
        Ok(self.send(Method::POST, path, Some(body), key).await?.2)
    }

    pub async fn request(&self, m: Method, path: &str, body: Option<Value>, key: Option<&str>) -> R<Value> {
        Ok(self.send(m, path, body, key).await?.2)
    }

    pub async fn health(&self) -> R<()> {
        self.get("/api/v1/health").await.map(|_| ())
    }

    // ---------- masuk ----------

    pub async fn start_login(&self) -> R<DeviceLogin> {
        let v = self
            .post("/api/v1/cli/auth/start", json!({
                "client_name":"OpenKlip","client_version":env!("CARGO_PKG_VERSION"),
                "client_os":std::env::consts::OS,"requested_scopes":"cli:full"}), None)
            .await?;
        let d: DeviceLogin = parse(v)?;
        // Halaman persetujuan harus berada di instance yang sama dengan yang dipilih pengguna.
        let u = Url::parse(&d.verification_url).map_err(|_| ApiError::Other("alamat masuk tidak valid".into()))?;
        if u.origin() != self.base.origin() && !(is_local(&u) && is_local(&self.base)) {
            return Err(ApiError::Other(format!("OpenPost mengarahkan masuk ke alamat lain ({})", u.host_str().unwrap_or("?"))));
        }
        Ok(d)
    }

    pub async fn poll_login(&self, device_code: &str) -> R<LoginPoll> {
        let v = self.post("/api/v1/cli/auth/poll", json!({"device_code":device_code}), None).await?;
        Ok(match v["status"].as_str() {
            Some("approved") => match opt(&v["token"]) {
                Some(t) => LoginPoll::Approved(t),
                None => LoginPoll::Expired,
            },
            Some("access_denied") => LoginPoll::Denied,
            Some("expired_token") => LoginPoll::Expired,
            _ => LoginPoll::Pending,
        })
    }

    pub async fn workspaces(&self) -> R<Vec<Workspace>> {
        parse(self.get("/api/v1/workspaces").await?)
    }

    pub async fn create_workspace(&self, name: &str) -> R<()> {
        self.post("/api/v1/workspaces", json!({"name":name}), None).await.map(|_| ())
    }

    pub async fn accounts(&self, workspace: &str) -> R<Vec<Account>> {
        parse(self.get(&format!("/api/v1/accounts?workspace_id={}", enc(workspace))).await?)
    }

    // ---------- media ----------

    pub async fn upload_media(&self, workspace: &str, file: &Path, key: &str) -> R<String> {
        let size = std::fs::metadata(file).map_err(|e| ApiError::Other(format!("berkas klip: {e}")))?.len();
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("klip.mp4");
        let s = self
            .post("/api/v1/media/upload-session", json!({
                "workspace_id":workspace,"filename":name,"mime_type":mime(file),"size":size,"accept_multipart":false}), Some(key))
            .await?;
        let id = opt(&s["media_id"]).ok_or_else(|| ApiError::Other("sesi unggah tanpa ID media".into()))?;
        if s["deduped"].as_bool() == Some(true) {
            return Ok(id);
        }
        let up = &s["upload"];
        if up["mode"].as_str() == Some("multipart") {
            return Err(ApiError::Other("penyimpanan OpenPost meminta unggah multipart yang belum didukung".into()));
        }
        let url = self.resolve(up["url"].as_str().unwrap_or(""))?;
        let f = tokio::fs::File::open(file).await.map_err(|e| ApiError::Other(e.to_string()))?;
        let method = Method::from_bytes(up["method"].as_str().unwrap_or("PUT").as_bytes()).unwrap_or(Method::PUT);
        let mut r = self
            .http
            .request(method, url.clone())
            .timeout(Duration::from_secs(1800))
            .header("Content-Length", size)
            .body(reqwest::Body::wrap_stream(tokio_util::io::ReaderStream::new(f)));
        for (k, v) in up["headers"].as_object().into_iter().flatten() {
            if !k.eq_ignore_ascii_case("host") && !k.eq_ignore_ascii_case("content-length") {
                r = r.header(k, v.as_str().unwrap_or(""));
            }
        }
        // Token hanya untuk instance sendiri, tidak untuk URL penyimpanan pihak lain.
        if url.origin() == self.base.origin()
            && let Some(t) = &self.token
        {
            r = r.bearer_auth(t);
        }
        check(r.send().await?).await?;

        let complete = s["complete_url"].as_str().unwrap_or("").to_string();
        for _ in 0..120 {
            let (st, wait, _) = self
                .send(Method::POST, &complete, Some(json!({"workspace_id":workspace,"accept_pending":true})), None)
                .await?;
            if st != StatusCode::ACCEPTED {
                return Ok(id);
            }
            tokio::time::sleep(Duration::from_secs(wait.unwrap_or(2).clamp(1, 60) as u64)).await;
        }
        Err(ApiError::Transport("OpenPost belum selesai memeriksa media".into()))
    }

    // ---------- publikasi ----------

    pub async fn create_publication(&self, n: &NewPublication<'_>, key: &str) -> R<(String, Remote)> {
        let v = self.post("/api/v1/publications", publication_body(n), Some(key)).await?;
        let id = opt(&v["id"]).ok_or_else(|| ApiError::Other("publikasi tanpa ID".into()))?;
        Ok((id, parse_remote(&v)))
    }

    pub async fn publication(&self, id: &str) -> R<Remote> {
        Ok(parse_remote(&self.get(&format!("/api/v1/publications/{}", enc(id))).await?))
    }

    pub async fn publish_now(&self, id: &str, revision: i64, key: &str) -> R<()> {
        self.post(&format!("/api/v1/publications/{}/publish-now", enc(id)), json!({"expected_revision":revision}), Some(key))
            .await
            .map(|_| ())
    }

    pub async fn retry(&self, id: &str, account: &str) -> R<()> {
        self.send(Method::POST, &format!("/api/v1/publications/{}/renditions/{}/retry", enc(id), enc(account)), None, None)
            .await
            .map(|_| ())
    }

    pub async fn post_analytics(&self, workspace: &str, id: &str) -> R<Value> {
        self.get(&format!("/api/v1/analytics/posts/{}?workspace_id={}", enc(id), enc(workspace))).await
    }
}

pub fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        _ => "video/mp4",
    }
}

pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn parse<T: serde::de::DeserializeOwned>(v: Value) -> R<T> {
    serde_json::from_value(v).map_err(|e| ApiError::Other(format!("jawaban OpenPost tidak dikenali: {e}")))
}

async fn check(r: reqwest::Response) -> R<(StatusCode, Option<i64>, Value)> {
    let st = r.status();
    let wait = r.headers().get("Retry-After").and_then(|h| h.to_str().ok()).and_then(|s| s.parse::<i64>().ok());
    let raw = r.bytes().await?;
    let v: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
    if st.is_success() {
        return Ok((st, wait, v));
    }
    let mut message = opt(&v["detail"]).or_else(|| opt(&v["message"])).or_else(|| opt(&v["title"])).unwrap_or_else(|| "tanpa keterangan".into());
    for e in v["errors"].as_array().into_iter().flatten().take(3) {
        if let Some(m) = opt(&e["message"]) {
            message.push_str("; ");
            message.push_str(&m);
        }
    }
    Err(ApiError::Http { status: st.as_u16(), message, retry_after: wait })
}

pub fn publication_body(n: &NewPublication<'_>) -> Value {
    let tags = n.hashtags.join(" ");
    let caption = format!("{}\n\n{}\n\n{}", n.title, n.description, tags).trim().to_string();
    let media = json!([{"media_id":n.media_id,"role":"attachment"}]);
    let (body, settings) = match n.platform {
        "youtube" => {
            let desc = format!("{}\n\n{}", n.description, tags).replace(['<', '>'], "");
            let kw = n.hashtags.iter().map(|h| h.trim_start_matches('#')).collect::<Vec<_>>().join(",");
            (desc.clone(), json!({"privacy":n.youtube_privacy,"title":n.title.replace(['<', '>'], ""),"description":desc,
                "tags":kw,"category_id":n.youtube_category,"self_declared_made_for_kids":false}))
        }
        "instagram" => (caption.clone(), json!({"share_to_feed":true})),
        _ => (caption.clone(), json!({})),
    };
    let profile = match n.platform {
        "youtube" => "youtube.short",
        "instagram" => "instagram.reel",
        _ => "facebook.reel",
    };
    json!({
        "workspace_id":n.workspace_id,"title":n.title,"source_text":caption,
        "creation_preset":"short_video","content_profile":"short_video",
        "media":media,
        "renditions":[{"social_account_id":n.account_id,"profile":"short_video","output_profile":profile,
            "title":n.title,"body":body,"description":body,"media":media,"settings":settings}],
        "metadata":{"source":"openklip"}
    })
}

pub fn parse_remote(v: &Value) -> Remote {
    let r = &v["renditions"][0];
    let d = &r["delivery"];
    Remote {
        revision: v["revision"].as_i64().unwrap_or(0),
        status: opt(&r["status"]).or_else(|| opt(&v["status"])).unwrap_or_default(),
        url: opt(&r["external_url"]).or_else(|| opt(&d["external_url"])),
        post_id: opt(&r["external_id"]).or_else(|| opt(&d["external_id"])),
        error: opt(&r["error_message"]).or_else(|| opt(&d["terminal_reason"])),
        error_code: opt(&r["error_code"]).or_else(|| opt(&d["error_code"])),
        http_status: r["error_http_status"].as_i64().or_else(|| d["error_http_status"].as_i64()),
        retryable: r["error_retryable"].as_bool().unwrap_or(false),
        retry_at: opt(&r["error_retry_at"]).and_then(|s| s.parse().ok()),
        recovery: opt(&d["recovery_action"]).unwrap_or_else(|| "none".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_url_rules() {
        assert!(parse_base("http://localhost:8095/").is_ok());
        assert!(parse_base("http://contoh.id").is_err());
        assert_eq!(parse_base("social.contoh.id").unwrap().as_str(), "https://social.contoh.id/");
    }

    #[test]
    fn youtube_body_has_required_settings() {
        let tags = vec!["#gaming".to_string(), "#windah".to_string()];
        let b = publication_body(&NewPublication {
            workspace_id: "w", account_id: "a", platform: "youtube", media_id: "m", title: "Judul", description: "D <3",
            hashtags: &tags, youtube_privacy: "public", youtube_category: "20",
        });
        let s = &b["renditions"][0]["settings"];
        assert_eq!(s["privacy"], "public");
        assert_eq!(s["category_id"], "20");
        assert_eq!(s["tags"], "gaming,windah");
        assert!(!s["description"].as_str().unwrap().contains('<'));
    }
}
