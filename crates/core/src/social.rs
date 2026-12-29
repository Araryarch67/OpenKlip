//! Layar sosial media lewat API OpenPost: kalender, tulis post, jadwal rutin, inbox, analitik, ide,
//! media, dan tautan. Jawaban diteruskan sebagai JSON ke antarmuka.

use crate::openpost::{OpenPost, enc};
use anyhow::{Context, Result, bail};
use reqwest::Method;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn t<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("").trim()
}

fn need<'a>(a: &'a Value, k: &str, msg: &'static str) -> Result<&'a str> {
    Some(t(a, k)).filter(|s| !s.is_empty()).context(msg)
}

fn query(ws: &str, a: &Value, keys: &[&str]) -> String {
    let mut q = format!("?workspace_id={}", enc(ws));
    for k in keys {
        let v = match &a[*k] {
            Value::String(s) if !s.is_empty() => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(true) => "true".into(),
            _ => continue,
        };
        q += &format!("&{k}={}", enc(&v));
    }
    q
}

fn is_video(p: &Path) -> bool {
    crate::openpost::mime(p).starts_with("video/")
}

/// Isi permintaan post baru untuk satu atau banyak akun.
pub fn post_body(ws: &str, a: &Value, media: &[(String, bool)], accounts: &[(String, String)]) -> Result<Value> {
    let text = t(a, "text");
    let title = Some(t(a, "title")).filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| text.lines().next().unwrap_or("Post").chars().take(80).collect());
    let video = media.iter().any(|m| m.1);
    if video && media.len() > 1 {
        bail!("pakai satu video saja, atau beberapa foto");
    }
    if text.is_empty() && media.is_empty() {
        bail!("tulis isi post atau tambahkan media");
    }
    let profile = match media.len() {
        0 => "short_text",
        _ if t(a, "kind") == "story" => "story",
        1 if video && t(a, "kind") == "video" => "long_video",
        1 if video => "short_video",
        1 => "image_post",
        _ => "carousel",
    };
    let m: Vec<Value> = media.iter().map(|m| json!({"media_id":m.0,"role":"attachment"})).collect();
    let mut b = json!({
        "workspace_id":ws,"title":if title.is_empty() { "Post".to_string() } else { title.clone() },"source_text":text,"content_profile":profile,"media":m,
        "metadata":{"source":"openklip"}
    });
    let youtube = accounts.iter().any(|x| x.1 == "youtube");
    if youtube && !video {
        bail!("YouTube hanya menerima video. Lepas pilihan YouTube atau tambahkan video.");
    }
    if youtube {
        // YouTube butuh judul dan privasi, jadi tiap tujuan ditulis lengkap.
        b["renditions"] = accounts
            .iter()
            .map(|(id, platform)| {
                let s = if platform == "youtube" {
                    let clean = |s: &str| s.replace(['<', '>'], "");
                    json!({"privacy":Some(t(a, "privacy")).filter(|p| !p.is_empty()).unwrap_or("public"),"title":clean(&title),"description":clean(text),
                        "category_id":Some(t(a, "category")).filter(|p| !p.is_empty()).unwrap_or("20"),"self_declared_made_for_kids":false})
                } else {
                    json!({})
                };
                json!({"social_account_id":id,"profile":profile,"title":title,"body":text,"description":text,"media":m,"settings":s})
            })
            .collect();
    } else {
        b["social_account_ids"] = accounts.iter().map(|x| x.0.clone()).collect();
    }
    let at = t(a, "at");
    if !at.is_empty() {
        let d: chrono::DateTime<chrono::Utc> = at.parse().context("waktu tidak valid")?;
        if d < chrono::Utc::now() {
            bail!("waktu terbit sudah lewat");
        }
        b["scheduled_at"] = json!(d.to_rfc3339());
    }
    Ok(b)
}

pub async fn call(api: &OpenPost, ws: &str, name: &str, a: &Value) -> Result<Value> {
    let id = || need(a, "id", "pilih dulu itemnya").map(enc);
    let rev = || json!({"expected_revision":a["revision"].as_i64().unwrap_or(0)});
    // Tombol yang ditekan dua kali tidak membuat dua post; kuncinya dibuat antarmuka per aksi.
    let key = Some(t(a, "key")).filter(|k| !k.is_empty());
    let get = |p: String| async move { api.request(Method::GET, &p, None, None).await };
    let send = |m: Method, p: String, b: Value| async move { api.request(m, &p, Some(b), key).await };
    Ok(match name {
        "posts.list" => get(format!("/api/v1/publications{}", query(ws, a, &["activity_bucket", "search", "calendar_from", "calendar_before", "calendar_order", "limit", "offset"]))).await?,
        "posts.create" => {
            let mode = t(a, "mode");
            let accounts: Vec<(String, String)> = a["accounts"].as_array().into_iter().flatten().map(|x| (t(x, "id").to_string(), t(x, "platform").to_string())).collect();
            if accounts.is_empty() && mode != "draft" {
                bail!("pilih minimal satu akun");
            }
            if mode == "schedule" && t(a, "at").is_empty() {
                bail!("pilih waktu terbit");
            }
            let key = key.context("kunci aksi kosong")?;
            let files: Vec<PathBuf> = a["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(PathBuf::from).collect();
            for f in &files {
                if !f.is_file() {
                    bail!("berkas tidak ditemukan: {}", f.display());
                }
            }
            // Diperiksa sebelum unggah supaya kesalahan isi tidak membuang waktu unggah.
            let probe: Vec<(String, bool)> = files.iter().map(|f| (String::new(), is_video(f))).collect();
            post_body(ws, a, &probe, &accounts)?;
            let mut media = vec![];
            for (i, f) in files.iter().enumerate() {
                media.push((api.upload_media(ws, f, &format!("{key}-m{i}")).await?, is_video(f)));
            }
            for m in a["media"].as_array().into_iter().flatten() {
                media.push((t(m, "id").into(), m["video"].as_bool().unwrap_or(false)));
            }
            let b = post_body(ws, a, &media, &accounts)?;
            let v = api.request(Method::POST, "/api/v1/publications", Some(b), Some(&format!("{key}-buat"))).await?;
            let pid = enc(v["id"].as_str().context("OpenPost tidak mengirim ID post")?);
            let step = match mode {
                "now" => "publish-now",
                "schedule" => "schedule",
                _ => return Ok(v),
            };
            api.request(Method::POST, &format!("/api/v1/publications/{pid}/{step}"), Some(json!({"expected_revision":v["revision"]})), Some(&format!("{key}-{step}")))
                .await
                .map_err(|e| anyhow::anyhow!("Post tersimpan sebagai draf, tetapi belum diantrekan: {e}"))?;
            v
        }
        "posts.publish" => send(Method::POST, format!("/api/v1/publications/{}/publish-now", id()?), rev()).await?,
        "posts.cancel" => send(Method::POST, format!("/api/v1/publications/{}/cancel", id()?), rev()).await?,
        "posts.retry" => api.request(Method::POST, &format!("/api/v1/publications/{}/retry-failed", id()?), None, key).await?,
        "posts.delete" => {
            let p = format!("/api/v1/publications/{}?confirm=true&expected_revision={}", id()?, a["revision"].as_i64().unwrap_or(0));
            api.request(Method::DELETE, &p, None, None).await?
        }
        "slots.list" => get(format!("/api/v1/posting-schedules{}", query(ws, a, &[]))).await?,
        "slots.next" => get(format!("/api/v1/posting-schedules/next-slot{}", query(ws, a, &[]))).await?,
        "slots.add" => {
            let (d, h, m) = (a["day"].as_i64().unwrap_or(0), a["hour"].as_i64().unwrap_or(0), a["minute"].as_i64().unwrap_or(0));
            if !(0..7).contains(&d) || !(0..24).contains(&h) || !(0..60).contains(&m) {
                bail!("waktu tidak valid");
            }
            let off = chrono::Local::now().offset().local_minus_utc() as i64 / 60;
            let utc = (d * 1440 + h * 60 + m - off).rem_euclid(7 * 1440);
            send(Method::POST, "/api/v1/posting-schedules".into(), json!({
                "workspace_id":ws,"local_day_of_week":d,"local_hour":h,"local_minute":m,"day_of_week":utc / 1440,"utc_hour":utc / 60 % 24,"utc_minute":utc % 60
            })).await?
        }
        "slots.suggest" => send(Method::POST, "/api/v1/posting-schedules/suggest".into(), json!({"workspace_id":ws,"posts_per_day":a["per_day"].as_i64().unwrap_or(2).clamp(1, 8),"replace":false})).await?,
        "slots.delete" => api.request(Method::DELETE, &format!("/api/v1/posting-schedules/{}", id()?), None, None).await?,
        "inbox.summary" => get(format!("/api/v1/inbox/summary{}", query(ws, a, &[]))).await?,
        "inbox.comments" => get(format!("/api/v1/engagement{}", query(ws, a, &["platform", "search", "unread_only", "archived", "follow_up_only", "limit", "cursor"]))).await?,
        "inbox.messages" => get(format!("/api/v1/messages{}", query(ws, a, &["platform", "search", "unread_only", "archived", "follow_up_only", "limit", "cursor"]))).await?,
        "inbox.thread" => get(format!("/api/v1/messages/{}{}", id()?, query(ws, a, &["cursor"]))).await?,
        "inbox.send" => {
            let m = need(a, "text", "tulis pesannya dulu")?;
            send(Method::POST, format!("/api/v1/messages/{}/send", id()?), json!({"workspace_id":ws,"message":m,"client_operation_id":key})).await?
        }
        "inbox.action" => {
            let act = t(a, "action");
            if !["reply", "hide", "delete", "like", "unlike"].contains(&act) {
                bail!("aksi tidak dikenal");
            }
            let mut b = json!({"workspace_id":ws,"action":act,"client_operation_id":key});
            if act == "reply" {
                b["message"] = json!(need(a, "text", "tulis balasannya dulu")?);
            }
            send(Method::POST, format!("/api/v1/engagement/{}/actions", id()?), b).await?
        }
        "inbox.state" => {
            let mut b = json!({"workspace_id":ws});
            for k in ["read", "archived", "follow_up"] {
                if a[k].is_boolean() {
                    b[k] = a[k].clone();
                }
            }
            if a["message"].as_bool() == Some(true) {
                send(Method::POST, format!("/api/v1/messages/{}/state", id()?), b).await?
            } else {
                b["ids"] = json!([need(a, "id", "pilih komentar dulu")?]);
                send(Method::POST, "/api/v1/engagement/state".into(), b).await?
            }
        }
        "inbox.refresh" => send(Method::POST, "/api/v1/engagement-and-messaging/refresh".into(), json!({"workspace_id":ws})).await?,
        "analytics.get" => get(format!("/api/v1/analytics{}", query(ws, a, &["days", "account_id", "sort", "limit"]))).await?,
        "analytics.refresh" => send(Method::POST, "/api/v1/analytics/refresh".into(), json!({"workspace_id":ws})).await?,
        "ideas.list" => get(format!("/api/v1/scratchpad{}", query(ws, a, &["search", "limit", "offset"]))).await?,
        "ideas.save" => {
            let text = need(a, "text", "tulis idenya dulu")?;
            let mut b = json!({"workspace_id":ws,"text":text});
            // PUT mengganti seluruh isi, jadi bagian lain dikirim balik apa adanya.
            for k in ["draft_text", "source_url", "source_author", "source_excerpt", "planned_date", "media_ids", "reference_ids", "voice_profile_id"] {
                if !a[k].is_null() {
                    b[k] = a[k].clone();
                }
            }
            if t(a, "id").is_empty() {
                send(Method::POST, "/api/v1/scratchpad".into(), b).await?
            } else {
                b["expected_revision"] = a["revision"].clone();
                send(Method::PUT, format!("/api/v1/scratchpad/{}", id()?), b).await?
            }
        }
        "ideas.delete" => {
            let p = format!("/api/v1/scratchpad/{}{}&expected_revision={}", id()?, query(ws, a, &[]), a["revision"].as_i64().unwrap_or(0));
            api.request(Method::DELETE, &p, None, None).await?
        }
        "media.list" => get(format!("/api/v1/media{}", query(ws, a, &["search", "type", "limit", "offset"]))).await?,
        "media.upload" => json!({"id": api.upload_media(ws, Path::new(need(a, "path", "pilih berkas dulu")?), key.context("kunci aksi kosong")?).await?}),
        "media.delete" => api.request(Method::DELETE, &format!("/api/v1/media/{}", id()?), None, None).await?,
        "links.list" => get(format!("/api/v1/workspaces/{}/links", enc(ws))).await?,
        "links.create" => {
            let u = need(a, "url", "tempel tautannya dulu")?;
            if !u.starts_with("https://") && !u.starts_with("http://") {
                bail!("tautan harus diawali https://");
            }
            let k = key.context("kunci aksi kosong")?;
            send(Method::POST, format!("/api/v1/workspaces/{}/links", enc(ws)), json!({"request_id":k,"links":[{"destination":u,"title":t(a, "title")}]})).await?
        }
        "notifications.list" => get(format!("/api/v1/notifications{}", query(ws, a, &["limit"]))).await?,
        "notifications.read" => send(Method::POST, "/api/v1/notifications/read".into(), json!({"workspace_id":ws,"all":true})).await?,
        _ => bail!("perintah tidak dikenal: {name}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_post_bodies() {
        let acc = |p: &str| vec![("a1".to_string(), p.to_string())];
        let b = post_body("w", &json!({"text":"Halo\ndunia"}), &[], &acc("x")).unwrap();
        assert_eq!((b["content_profile"].as_str(), b["title"].as_str()), (Some("short_text"), Some("Halo")));
        assert_eq!(b["social_account_ids"][0], "a1");
        let img = [("m1".to_string(), false), ("m2".to_string(), false)];
        assert_eq!(post_body("w", &json!({"text":"x"}), &img, &acc("instagram")).unwrap()["content_profile"], "carousel");
        assert!(post_body("w", &json!({"text":"x"}), &img, &acc("youtube")).is_err());
        let v = post_body("w", &json!({"text":"x <b>","title":"J"}), &[("m".into(), true)], &acc("youtube")).unwrap();
        assert_eq!(v["renditions"][0]["settings"]["description"], "x b");
        assert!(post_body("w", &json!({"text":"x","at":"2020-01-01T00:00:00Z"}), &[], &acc("x")).is_err());
        assert!(post_body("w", &json!({}), &[], &acc("x")).is_err());
    }

    #[test]
    fn query_skips_empty() {
        assert_eq!(query("w 1", &json!({"a":"","b":"x&y","c":3,"d":false}), &["a", "b", "c", "d"]), "?workspace_id=w%201&b=x%26y&c=3");
    }
}
