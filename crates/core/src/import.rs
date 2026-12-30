//! Impor riwayat EtaKlip: ID sumber yang sudah dipakai dan publikasi yang sudah terkonfirmasi.
//! Format JSON: `{"sources":[{id,channel_id,title,ended_at,publications:[{platform,account,url,post_id,published_at}]}]}`,
//! atau CSV/teks dengan satu baris `id[,kanal[,judul]]`.

use crate::db::{Db, PubUpdate};
use crate::model::{ClipStatus, PublicationStatus, SourceEntry};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct File {
    sources: Vec<Src>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Src {
    id: String,
    channel_id: String,
    title: String,
    ended_at: Option<DateTime<Utc>>,
    publications: Vec<Pubn>,
}

#[derive(Debug, Deserialize)]
struct Pubn {
    platform: String,
    #[serde(default)]
    account: String,
    url: Option<String>,
    post_id: Option<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub sources: usize,
    pub publications: usize,
}

/// Ambil ID dari tautan YouTube atau ID polos.
pub fn video_id(s: &str) -> Option<String> {
    let s = s.trim();
    let tail = ["v=", "youtu.be/", "/live/", "/shorts/"].iter().find_map(|k| s.split_once(k).map(|x| x.1)).unwrap_or(s);
    let id: String = tail.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    (id.len() == 11).then_some(id)
}

fn parse(raw: &str) -> Result<Vec<Src>> {
    if raw.trim_start().starts_with('{') {
        return Ok(serde_json::from_str::<File>(raw).context("format riwayat")?.sources);
    }
    let out: Vec<Src> = raw
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, ',').map(|x| x.trim().trim_matches('"').to_string());
            Some(Src { id: video_id(&p.next()?)?, channel_id: p.next().unwrap_or_default(), title: p.next().unwrap_or_default(), ..Default::default() })
        })
        .collect();
    if out.is_empty() {
        bail!("tidak ada ID video YouTube yang terbaca di berkas ini");
    }
    Ok(out)
}

/// Impor bersifat idempoten: berkas yang sama boleh diimpor berkali-kali.
pub fn import(db: &Db, path: &Path) -> Result<Imported> {
    let raw = std::fs::read_to_string(path).with_context(|| format!("membaca {}", path.display()))?;
    let list = parse(&raw)?;
    let tx = db.conn.unchecked_transaction()?;
    let mut n = Imported::default();
    let known: std::collections::HashSet<String> = db.usage_records()?.into_iter().map(|u| u.source_id).collect();
    for s in list {
        if s.id.is_empty() {
            bail!("ada sumber tanpa ID");
        }
        let e = SourceEntry {
            id: s.id.clone(), channel_id: s.channel_id.clone(), title: s.title.clone(), views: None, likes: None, ended_at: s.ended_at,
            duration_s: None, live_status: Some("was_live".into()), has_transcript: None, verified: false, list_index: 0,
        };
        db.record_usage(&e, "import")?;
        n.sources += usize::from(!known.contains(&s.id));
        if s.publications.is_empty() || known.contains(&s.id) {
            continue;
        }
        let clip = db.create_clip(None, "import", Some(&s.id), Some(&s.channel_id), None, "{}")?;
        db.set_clip_copy(clip, &s.title, "", "")?;
        db.set_clip_status(clip, ClipStatus::Imported, "Riwayat EtaKlip")?;
        for p in s.publications {
            let id = db.ensure_publication(clip, &p.platform, &p.account)?;
            db.update_publication(&id, &PubUpdate {
                post_url: p.url, platform_post_id: p.post_id,
                ..PubUpdate::new(PublicationStatus::Published, "Terkonfirmasi di riwayat EtaKlip")
            })?;
            // Riwayat lama tidak perlu notifikasi.
            db.claim_notification(&id)?;
            n.publications += 1;
        }
    }
    tx.commit()?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_once() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("r.json");
        std::fs::write(&f, r#"{"sources":[{"id":"aaaaaaaaaaa","channel_id":"windah","title":"T","publications":[{"platform":"youtube","account":"x","url":"https://youtu.be/z"}]}]}"#).unwrap();
        let db = Db::open_in_memory().unwrap();
        assert_eq!(import(&db, &f).unwrap(), Imported { sources: 1, publications: 1 });
        assert_eq!(import(&db, &f).unwrap(), Imported::default());
        assert_eq!(db.usage_records().unwrap().len(), 1);
    }

    #[test]
    fn reads_links_and_ids() {
        assert_eq!(video_id("https://www.youtube.com/watch?v=abcdefghijk&t=1").as_deref(), Some("abcdefghijk"));
        assert_eq!(video_id("https://youtu.be/abc-_fghijk").as_deref(), Some("abc-_fghijk"));
        assert_eq!(video_id("id"), None);
        assert_eq!(parse("id,channel\nabcdefghijk,windah,Judul, koma\n").unwrap()[0].title, "Judul, koma");
    }
}
