//! Antrean publikasi: satu publikasi OpenPost per tujuan, jadi tiap platform berjalan dan diulang sendiri.
//! Pembuatan dan pengiriman memakai kunci idempoten tetap. Setelah koneksi putus, status layanan
//! dicocokkan dulu sebelum ada pengiriman ulang.

use crate::config::Settings;
use crate::db::{Db, PubUpdate, PublicationRow};
use crate::model::PublicationStatus as S;
use crate::openpost::{ApiError, NewPublication, OpenPost, Remote};
use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub type SharedDb = Arc<Mutex<Db>>;

pub const MAX_ATTEMPTS: i64 = 6;

pub const ACTIVE: &[S] = &[S::Queued, S::Submitting, S::Submitted, S::WaitingQuota, S::RetryScheduled, S::NeedsCheck];

pub fn platform_label(p: &str) -> &'static str {
    match p {
        "youtube" => "YouTube Shorts",
        "facebook" => "Facebook Reels",
        "instagram" => "Instagram Reels",
        _ => "Platform lain",
    }
}

/// Buat tugas untuk tiap platform yang punya akun. Mengembalikan platform yang diantrekan.
pub fn enqueue(db: &Db, settings: &Settings, clip_id: i64) -> Result<Vec<String>> {
    // Video panjang melewati batas Reels, jadi tujuannya hanya YouTube.
    let long = db.clip(clip_id)?.is_some_and(|c| c.kind == crate::long::KIND);
    let targets = settings.targets();
    let mut out = vec![];
    for p in settings.platforms.iter().filter(|p| !long || *p == "youtube") {
        let mut list = targets.get(p).cloned().unwrap_or_default();
        if settings.account_mode == "giliran" && list.len() > 1 {
            list = vec![turn(db, clip_id, p, list)?];
        }
        for acc in &list {
            db.ensure_publication(clip_id, p, acc)?;
            out.push(p.clone());
        }
    }
    Ok(out)
}

/// Akun yang paling lama tidak mendapat klip. Klip yang sudah punya tujuan tetap di akun itu.
fn turn(db: &Db, clip: i64, platform: &str, list: Vec<String>) -> Result<String> {
    if let Some(p) = db.publications_for_clip(clip)?.into_iter().find(|p| p.platform == platform && list.contains(&p.account)) {
        return Ok(p.account);
    }
    let last = |a: &String| db.conn.query_row("SELECT COALESCE(MAX(rowid),0) FROM publications WHERE platform=?1 AND account=?2", [platform, a], |r| r.get::<_, i64>(0));
    let mut best = (i64::MAX, String::new());
    for a in list {
        let n = last(&a)?;
        if n < best.0 {
            best = (n, a);
        }
    }
    Ok(best.1)
}

/// Antrekan ke akun yang dipilih pengguna untuk klip ini saja.
pub fn enqueue_to(db: &Db, clip_id: i64, accounts: &[String]) -> Result<usize> {
    let long = db.clip(clip_id)?.is_some_and(|c| c.kind == crate::long::KIND);
    let mut list = vec![];
    for id in accounts {
        let a = db.account(id)?.context("akun tidak ditemukan")?;
        anyhow::ensure!(a.active, "akun {} perlu disambungkan ulang dulu", a.name);
        anyhow::ensure!(!long || a.platform == "youtube", "video panjang hanya terbit di YouTube");
        list.push(a);
    }
    for a in &list {
        db.ensure_publication(clip_id, &a.platform, &a.id)?;
    }
    Ok(list.len())
}

/// Langkah berikutnya berdasarkan status di OpenPost.
#[derive(Debug, PartialEq)]
pub enum Next {
    Published,
    PublishNow,
    Wait(DateTime<Utc>),
    AskRetry,
    Quota(DateTime<Utc>),
    Retry(DateTime<Utc>),
    NeedsCheck,
    Fail,
}

fn is_quota(r: &Remote) -> bool {
    let c = r.error_code.as_deref().unwrap_or("").to_lowercase();
    r.http_status == Some(429) || ["quota", "rate_limit", "ratelimit", "too_many", "daily_limit"].iter().any(|k| c.contains(k))
}

pub fn decide(local: S, r: &Remote, attempts: i64, submitted_at: Option<DateTime<Utc>>, quota_minutes: i64, now: DateTime<Utc>) -> Next {
    match r.status.as_str() {
        "published" => Next::Published,
        "draft" | "ready" => Next::PublishNow,
        "failed" => {
            if r.recovery == "reconcile" {
                // Hasil di platform belum pasti: OpenPost masih mencocokkan, jangan kirim ulang.
                return Next::Wait(now + Duration::minutes(5));
            }
            if r.recovery == "manual_resolution" {
                return Next::NeedsCheck;
            }
            let can_retry = r.retryable || r.recovery == "retry";
            if matches!(local, S::WaitingQuota | S::RetryScheduled) && (can_retry || is_quota(r)) && attempts < MAX_ATTEMPTS {
                return Next::AskRetry;
            }
            if is_quota(r) && attempts < MAX_ATTEMPTS {
                return Next::Quota(r.retry_at.unwrap_or(now + Duration::minutes(quota_minutes)));
            }
            if can_retry && attempts < MAX_ATTEMPTS {
                return Next::Retry(r.retry_at.unwrap_or(now + Duration::minutes(backoff(attempts))));
            }
            Next::Fail
        }
        _ => {
            let age = submitted_at.map(|t| now - t).unwrap_or_default();
            if age > Duration::hours(24) {
                Next::NeedsCheck
            } else if age > Duration::minutes(10) {
                Next::Wait(now + Duration::minutes(5))
            } else {
                Next::Wait(now + Duration::seconds(20))
            }
        }
    }
}

fn backoff(attempts: i64) -> i64 {
    5 * (1 << attempts.clamp(0, 5))
}

pub struct Publisher<'a> {
    pub db: &'a SharedDb,
    pub settings: &'a Settings,
    pub api: &'a OpenPost,
}

fn upd(status: S, msg: impl Into<String>) -> PubUpdate {
    PubUpdate::new(status, msg)
}

impl Publisher<'_> {
    fn save(&self, id: &str, u: PubUpdate) -> Result<()> {
        self.db.lock().unwrap().update_publication(id, &u)?;
        Ok(())
    }

    /// Proses semua tugas yang sudah waktunya. Kegagalan satu tujuan tidak menahan yang lain.
    pub async fn tick(&self) -> Result<Vec<PublicationRow>> {
        let now = Utc::now();
        let due: Vec<PublicationRow> = self
            .db
            .lock()
            .unwrap()
            .publications_with_status(ACTIVE)?
            .into_iter()
            .filter(|p| !crate::direct::is_own(&p.account) && p.retry_at.map(|t| t <= now).unwrap_or(true))
            .collect();
        let mut published = vec![];
        for p in due {
            if crate::pace::held(&self.db.lock().unwrap(), self.settings, &p)? {
                continue;
            }
            match self.step(&p).await {
                Ok(true) => published.extend(self.db.lock().unwrap().publication(&p.id)?),
                Ok(false) => {}
                Err(e) => tracing::warn!("publikasi {}: {e:#}", p.id),
            }
        }
        Ok(published)
    }

    async fn step(&self, p: &PublicationRow) -> Result<bool> {
        match self.advance(p).await {
            Ok(done) => Ok(done),
            Err(e) => {
                let Some(api) = e.downcast_ref::<ApiError>() else {
                    self.save(&p.id, PubUpdate { error: Some(format!("{e:#}")), ..upd(S::Failed, format!("{e:#}")) })?;
                    return Ok(false);
                };
                let u = classify_error(api, S::parse(&p.status).unwrap_or(S::Queued), p.attempts, self.settings.quota_retry_minutes, Utc::now());
                self.save(&p.id, u)?;
                Ok(false)
            }
        }
    }

    async fn advance(&self, p: &PublicationRow) -> Result<bool> {
        let (remote_id, remote) = match &p.request_id {
            Some(id) => (id.clone(), self.api.publication(id).await?),
            None => self.create(p).await?,
        };
        let local = S::parse(&p.status).unwrap_or(S::Queued);
        let now = Utc::now();
        match decide(local, &remote, p.attempts, p.submitted_at, self.settings.quota_retry_minutes, now) {
            Next::Published => {
                self.save(&p.id, PubUpdate {
                    post_url: remote.url,
                    platform_post_id: remote.post_id,
                    ..upd(S::Published, "Terkonfirmasi terbit")
                })?;
                return Ok(true);
            }
            Next::PublishNow => {
                self.api.publish_now(&remote_id, remote.revision, &format!("{}-publish-{}", p.id, p.attempts)).await?;
                self.save(&p.id, PubUpdate {
                    retry_at: Some(now + Duration::seconds(15)), mark_submitted: true, attempt: true,
                    ..upd(S::Submitted, "Diterima OpenPost, menunggu konfirmasi platform")
                })?;
            }
            Next::AskRetry => {
                self.api.retry(&remote_id, &p.account).await?;
                self.save(&p.id, PubUpdate {
                    retry_at: Some(now + Duration::seconds(30)), mark_submitted: true, attempt: true,
                    ..upd(S::Submitted, "Percobaan ulang diterima OpenPost")
                })?;
            }
            Next::Wait(t) => {
                if local == S::Submitted {
                    self.db.lock().unwrap().touch_publication(&p.id, t)?;
                } else {
                    self.save(&p.id, PubUpdate { retry_at: Some(t), ..upd(S::Submitted, "Menunggu konfirmasi platform") })?;
                }
            }
            Next::Quota(t) => self.save(&p.id, PubUpdate {
                retry_at: Some(t), error: reason(&remote), ..upd(S::WaitingQuota, "Kuota platform tercapai")
            })?,
            Next::Retry(t) => self.save(&p.id, PubUpdate {
                retry_at: Some(t), error: reason(&remote), ..upd(S::RetryScheduled, "Gagal sementara, dijadwalkan ulang")
            })?,
            Next::NeedsCheck => self.save(&p.id, PubUpdate {
                retry_at: Some(now + Duration::minutes(30)),
                error: reason(&remote).or(Some("Hasil belum pasti. Periksa di OpenPost sebelum mengirim ulang.".into())),
                ..upd(S::NeedsCheck, "Perlu dicek di OpenPost")
            })?,
            Next::Fail => {
                let r = reason(&remote).unwrap_or_else(|| "Platform menolak unggahan".into());
                self.save(&p.id, PubUpdate { error: Some(r.clone()), ..upd(S::Failed, r) })?;
            }
        }
        Ok(false)
    }

    async fn create(&self, p: &PublicationRow) -> Result<(String, Remote)> {
        let media_key = format!("media:{}:{}", self.settings.openpost_workspace_id, p.clip_id);
        let (clip, media) = {
            let db = self.db.lock().unwrap();
            (db.clip(p.clip_id)?.context("klip tidak ditemukan")?, db.get_state(&media_key)?)
        };
        let path = clip.output_path.clone().context("klip belum punya berkas")?;
        if p.status != S::Submitting.code() {
            self.save(&p.id, upd(S::Submitting, "Mengirim klip ke OpenPost"))?;
        }
        let media = match media {
            Some(m) => m,
            None => {
                let m = self.api.upload_media(&self.settings.openpost_workspace_id, Path::new(&path), &format!("openklip-media-{}", p.id)).await?;
                self.db.lock().unwrap().set_state(&media_key, &m)?;
                m
            }
        };
        let tags: Vec<String> = clip.hashtags.as_deref().unwrap_or("").split_whitespace().map(String::from).collect();
        let (id, remote) = self
            .api
            .create_publication(&NewPublication {
                workspace_id: &self.settings.openpost_workspace_id,
                account_id: &p.account,
                platform: &p.platform,
                media_id: &media,
                title: clip.title.as_deref().unwrap_or("Klip"),
                description: clip.description.as_deref().unwrap_or(""),
                hashtags: &tags,
                youtube_privacy: &self.settings.youtube_privacy,
                youtube_category: &self.settings.youtube_category_id,
            }, &p.id)
            .await?;
        self.save(&p.id, PubUpdate { request_id: Some(id.clone()), ..upd(S::Submitting, "Publikasi dibuat di OpenPost") })?;
        Ok((id, remote))
    }
}

fn reason(r: &Remote) -> Option<String> {
    r.error.clone().or_else(|| r.error_code.clone())
}

/// Penolakan OpenPost yang hanya bisa dibereskan pengguna, dengan penjelasan yang mudah dipahami.
fn needs_user(message: &str) -> Option<&'static str> {
    let m = message.to_lowercase();
    if m.contains("public web address") {
        Some("Akun ini tersambung langsung ke Meta, dan Meta tidak bisa mengambil video dari komputermu. Sambungkan ulang akunnya lewat Zernio di OpenPost, lalu tekan Posting lagi di halaman Klip.")
    } else if m.contains("missing required publishing scopes") {
        Some("Akun ini belum memberi izin posting. Sambungkan ulang akunnya di OpenPost dan setujui semua izin, lalu tekan Posting lagi di halaman Klip.")
    } else if m.contains("needs_configuration") {
        Some("OpenPost belum disiapkan untuk platform ini. Sambungkan akunnya lewat Zernio di OpenPost, atau isi aplikasi pengembangnya di pengaturan OpenPost, lalu tekan Posting lagi di halaman Klip.")
    } else {
        None
    }
}

pub fn classify_error(e: &ApiError, current: S, attempts: i64, quota_minutes: i64, now: DateTime<Utc>) -> PubUpdate {
    let err = Some(e.to_string());
    let later = |s: S, m: i64, msg: &str, attempt: bool| PubUpdate {
        retry_at: Some(now + Duration::minutes(m)), error: err.clone(), attempt, ..upd(s, msg)
    };
    match e {
        // Hasil belum diketahui: status tetap, lalu dicocokkan lagi dengan kunci yang sama.
        ApiError::Transport(_) => later(current, 2, "Koneksi terputus, status akan dicocokkan", false),
        ApiError::Http { status: 401, .. } => later(current, 15, "Sesi OpenPost berakhir, hubungkan ulang", false),
        ApiError::Http { status: 402 | 429, retry_after, .. } => {
            let mut u = later(S::WaitingQuota, quota_minutes, "Kuota OpenPost tercapai", false);
            if let Some(s) = retry_after {
                u.retry_at = Some(now + Duration::seconds((*s).max(30)));
            }
            u
        }
        ApiError::Http { status, .. } if *status >= 500 => later(current, 5, "OpenPost sedang bermasalah", false),
        ApiError::Http { message, .. } if needs_user(message).is_some() => {
            let m = needs_user(message).unwrap_or_default();
            PubUpdate { error: Some(m.into()), attempt: true, ..upd(S::Failed, m) }
        }
        // OpenPost memeriksa video sebentar setelah diunggah.
        ApiError::Http { message, .. } if message.contains("still checking this video") => PubUpdate {
            retry_at: Some(now + Duration::seconds(20)), attempt: attempts < 2, ..upd(current, "OpenPost sedang memeriksa video")
        },
        _ if attempts + 1 >= 4 => PubUpdate { error: err.clone(), attempt: true, ..upd(S::Failed, e.to_string()) },
        _ => later(S::RetryScheduled, backoff(attempts), "Ditolak OpenPost, dicoba lagi", true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(status: &str) -> Remote {
        Remote { status: status.into(), recovery: "none".into(), ..Default::default() }
    }

    #[test]
    fn decisions() {
        let now = Utc::now();
        let d = |l, r: &Remote, a| decide(l, r, a, Some(now), 60, now);
        assert_eq!(d(S::Submitted, &remote("published"), 1), Next::Published);
        assert_eq!(d(S::Submitting, &remote("draft"), 0), Next::PublishNow);
        assert_eq!(d(S::Submitted, &remote("failed"), 1), Next::Fail);
        let quota = Remote { http_status: Some(429), ..remote("failed") };
        assert_eq!(d(S::Submitted, &quota, 1), Next::Quota(now + Duration::minutes(60)));
        assert_eq!(d(S::WaitingQuota, &quota, 1), Next::AskRetry);
        let unsure = Remote { recovery: "reconcile".into(), retryable: true, ..remote("failed") };
        assert!(matches!(d(S::RetryScheduled, &unsure, 1), Next::Wait(_)));
        assert_eq!(decide(S::Submitted, &remote("publishing"), 1, Some(now - Duration::hours(30)), 60, now), Next::NeedsCheck);
    }

    #[test]
    fn explains_what_the_user_must_fix() {
        let e = |m: &str| ApiError::Http { status: 400, message: m.into(), retry_after: None };
        let c = |m: &str, a| classify_error(&e(m), S::Submitting, a, 60, Utc::now());
        let u = c("Instagram: OpenPost is still checking this video. Instagram: Networks can only fetch media from a public web address.", 0);
        assert_eq!(u.status, S::Failed);
        assert!(u.error.unwrap().contains("Zernio"));
        let u = c("YouTube: OpenPost is still checking this video. You can schedule it in a moment.", 0);
        assert_eq!((u.status, u.error), (S::Submitting, None));
        assert!(u.retry_at.unwrap() < Utc::now() + Duration::seconds(30));
    }

    #[test]
    fn transport_error_keeps_status() {
        let now = Utc::now();
        let u = classify_error(&ApiError::Transport("putus".into()), S::Submitting, 0, 60, now);
        assert_eq!(u.status, S::Submitting);
        assert!(!u.attempt);
        let q = classify_error(&ApiError::Http { status: 429, message: "x".into(), retry_after: Some(120) }, S::Queued, 0, 60, now);
        assert_eq!((q.status, q.retry_at), (S::WaitingQuota, Some(now + Duration::seconds(120))));
    }
}
