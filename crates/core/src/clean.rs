//! Hapus video klip yang sudah tidak diperlukan. Catatannya tetap ada supaya momen yang sama tidak diambil lagi dan riwayat posting tetap terbaca.

use crate::config::Settings;
use crate::db::Db;
use crate::pipeline::clip_dir;
use anyhow::{Context, Result, bail};
use rusqlite::params;
use std::path::{Path, PathBuf};

const WAITING: &str = "video ini masih menunggu diunggah";

fn weigh(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if !m.is_dir() {
        return m.len();
    }
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| weigh(&e.path())).sum()
}

pub fn size(n: u64) -> String {
    if n >= 1_000_000_000 { format!("{:.1} GB", n as f64 / 1e9).replace('.', ",") } else { format!("{} MB", n.div_ceil(1_000_000)) }
}

fn output(db: &Db, id: i64) -> Result<Option<PathBuf>> {
    let (p, src): (Option<String>, Option<String>) =
        db.conn.query_row("SELECT output_path,source_path FROM clips WHERE id=?1 AND gone=0 AND kind<>'post' AND status<>'imported'", [id], |r| Ok((r.get(0)?, r.get(1)?))).context("klip tidak ditemukan")?;
    // Video asli milik pengguna tidak pernah ikut terhapus.
    Ok(p.filter(|p| Some(p) != src.as_ref()).map(PathBuf::from))
}

/// Alasan klip ini belum boleh dihapus.
fn held(db: &Db, id: i64, out: Option<&Path>) -> Result<Option<&'static str>> {
    let n = |q: &str, p: &dyn rusqlite::ToSql| db.conn.query_row(q, [p], |r| r.get::<_, i64>(0));
    if n("SELECT COUNT(*) FROM publications WHERE clip_id=?1 AND status NOT IN ('published','failed')", &id)? > 0 {
        return Ok(Some(WAITING));
    }
    if let Some(o) = out {
        let o = serde_json::json!(o).to_string();
        // Dipakai post lain yang belum terbit, termasuk draf.
        if n("SELECT COUNT(*) FROM clips c WHERE c.kind='post' AND instr(c.plan_json,?1)>0 AND (EXISTS(SELECT 1 FROM publications p WHERE p.clip_id=c.id AND p.status NOT IN ('published','failed'))
            OR (COALESCE(json_extract(c.plan_json,'$.state'),'')<>'cancelled' AND NOT EXISTS(SELECT 1 FROM publications p WHERE p.clip_id=c.id)))", &o)? > 0 {
            return Ok(Some("video ini masih dipakai draf atau post yang belum terbit"));
        }
    }
    Ok(None)
}

/// Hapus satu klip; mengembalikan ruang yang kembali, dalam byte.
pub fn delete(db: &Db, s: &Settings, id: i64) -> Result<u64> {
    let out = output(db, id)?;
    if let Some(why) = held(db, id, out.as_deref())? {
        bail!("{why}");
    }
    let mut freed = 0;
    if let Some(o) = &out {
        let n = weigh(o);
        match std::fs::remove_file(o) {
            Ok(()) => freed += n,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).context("videonya tidak bisa dihapus, mungkin sedang diputar di aplikasi lain"),
        }
    }
    // Versi lain hasil revisi; yang masih jadi keluaran klip lain dibiarkan.
    for p in crate::revise::files(db, id)? {
        let used: bool = db.conn.query_row("SELECT EXISTS(SELECT 1 FROM clips WHERE id<>?1 AND output_path=?2)", params![id, p], |r| r.get(0))?;
        let n = weigh(Path::new(&p));
        if !used && std::fs::remove_file(&p).is_ok() {
            freed += n;
        }
    }
    db.conn.execute("DELETE FROM revisions WHERE clip_id=?1", [id])?;
    db.conn.execute("UPDATE clips SET gone=1,output_path=NULL,doc_json=NULL WHERE id=?1", params![id])?;
    std::fs::remove_file(crate::upload::tidy_path(s, id)).ok();
    Ok(freed + sweep(db, s)?)
}

/// Buang folder kerja klip yang sudah dihapus, kecuali bahannya masih dipakai proyek lain.
fn sweep(db: &Db, s: &Settings) -> Result<u64> {
    let mut q = db.conn.prepare("SELECT id FROM clips WHERE gone=1")?;
    let ids: Vec<i64> = q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let editor = db.get_state("editor")?.unwrap_or_default();
    let mut freed = 0;
    for id in ids {
        let dir = clip_dir(s, id);
        if !dir.is_dir() {
            continue;
        }
        let key = serde_json::json!(dir.join("x")).to_string();
        let key = &key[1..key.len() - 2];
        let used: i64 = db.conn.query_row("SELECT COUNT(*) FROM clips WHERE gone=0 AND instr(doc_json,?1)>0", [key], |r| r.get(0))?;
        if used > 0 || editor.contains(key) {
            continue;
        }
        let n = weigh(&dir);
        if std::fs::remove_dir_all(&dir).is_ok() {
            freed += n;
        }
    }
    Ok(freed)
}

/// Klip lama yang melewati batas `keep` dan boleh dihapus, dari yang paling tua.
pub fn excess(db: &Db, s: &Settings, editing: Option<i64>) -> Result<Vec<i64>> {
    if s.keep_clips == 0 {
        return Ok(vec![]);
    }
    // Klip yang masih ditunggu video panjang otomatis dibiarkan.
    let pool = if s.long_every >= 2 { crate::long::unused(db)? } else { vec![] };
    let mut q = db.conn.prepare("SELECT id,output_path,status FROM clips WHERE gone=0 AND kind<>'post' AND status<>'imported' ORDER BY id DESC")?;
    let l: Vec<(i64, Option<String>, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
    let (mut n, mut out) = (0, vec![]);
    for (id, path, status) in l {
        let full = n >= s.keep_clips;
        n += path.is_some() as u32;
        if full && (path.is_some() || status == "failed") && editing != Some(id) && !pool.contains(&id) && held(db, id, path.as_deref().map(Path::new))?.is_none() {
            out.push(id);
        }
    }
    out.reverse();
    Ok(out)
}

/// Rapikan sampai batasnya; mengembalikan jumlah klip dan ruang yang kembali.
pub fn prune(db: &Db, s: &Settings, editing: Option<i64>) -> Result<(usize, u64)> {
    let l = excess(db, s, editing)?;
    let mut done = (0, 0);
    for id in l {
        match delete(db, s, id) {
            Ok(n) => done = (done.0 + 1, done.1 + n),
            Err(e) => tracing::warn!("klip {id} belum bisa dihapus: {e:#}"),
        }
    }
    Ok(done)
}

/// Ruang yang dipakai tiap klip.
pub fn storage(db: &Db, s: &Settings, editing: Option<i64>) -> Result<serde_json::Value> {
    let mut q = db.conn.prepare("SELECT id,output_path FROM clips WHERE gone=0 AND kind<>'post' AND status<>'imported'")?;
    let l: Vec<(i64, Option<String>)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut sizes = serde_json::Map::new();
    let mut total = 0;
    for (id, p) in l {
        let n = weigh(&clip_dir(s, id)) + crate::revise::files(db, id)?.iter().map(|p| weigh(Path::new(p))).sum::<u64>() + p.map(|p| weigh(Path::new(&p))).unwrap_or(0);
        total += n;
        sizes.insert(id.to_string(), n.into());
    }
    Ok(serde_json::json!({"total":total,"sizes":sizes,"excess":excess(db, s, editing)?.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Db, Settings) {
        let d = tempfile::tempdir().unwrap();
        let s = Settings { work_dir: d.path().join("kerja"), output_dir: d.path().join("hasil"), long_every: 0, keep_clips: 2, ..Default::default() };
        std::fs::create_dir_all(&s.output_dir).unwrap();
        (d, Db::open_in_memory().unwrap(), s)
    }

    fn clip(db: &Db, s: &Settings, doc: &str) -> i64 {
        db.conn.execute("INSERT INTO clips(kind,status,plan_json,doc_json,created_at,updated_at) VALUES('auto','ready','{}',?1,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')", [doc]).unwrap();
        let id = db.conn.last_insert_rowid();
        let f = s.output_dir.join(format!("{id}.mp4"));
        std::fs::write(&f, [0; 1000]).unwrap();
        std::fs::create_dir_all(clip_dir(s, id)).unwrap();
        std::fs::write(clip_dir(s, id).join("sumber.mp4"), [0; 500]).unwrap();
        db.conn.execute("UPDATE clips SET output_path=?1 WHERE id=?2", params![f.to_string_lossy(), id]).unwrap();
        id
    }

    fn publish(db: &Db, id: i64, status: &str) {
        db.conn.execute("INSERT INTO publications(id,clip_id,platform,account,status,created_at,updated_at) VALUES(?1,?2,'youtube','a',?3,'x','x')", params![format!("p{id}"), id, status]).unwrap();
    }

    #[test]
    fn prunes_the_oldest_but_keeps_what_is_waiting() {
        let (_d, db, s) = setup();
        let l: Vec<i64> = (0..6).map(|_| clip(&db, &s, "{}")).collect();
        publish(&db, l[0], "queued");
        publish(&db, l[1], "published");
        assert_eq!(excess(&db, &s, Some(l[2])).unwrap(), vec![l[1], l[3]]);
        assert_eq!(prune(&db, &s, Some(l[2])).unwrap(), (2, 3000));
        assert!(s.output_dir.join("1.mp4").exists() && !s.output_dir.join("2.mp4").exists() && !clip_dir(&s, l[1]).exists());
        assert!(delete(&db, &s, l[0]).unwrap_err().to_string().contains("menunggu"));
        // Catatan postingnya tetap ada.
        assert_eq!(db.publications_for_clip(l[1]).unwrap().len(), 1);
        assert_eq!(excess(&db, &Settings { keep_clips: 0, ..s.clone() }, None).unwrap(), Vec::<i64>::new());
    }

    #[test]
    fn keeps_material_another_project_uses() {
        let (_d, db, s) = setup();
        let a = clip(&db, &s, "{}");
        let b = clip(&db, &s, &serde_json::json!({"src":clip_dir(&s, a).join("sumber.mp4")}).to_string());
        assert_eq!(delete(&db, &s, a).unwrap(), 1000);
        assert!(clip_dir(&s, a).exists());
        assert_eq!(delete(&db, &s, b).unwrap(), 2000);
        assert!(!clip_dir(&s, a).exists());
    }

    #[test]
    fn never_touches_the_users_own_video() {
        let (d, db, s) = setup();
        let mine = d.path().join("punyaku.mp4");
        std::fs::write(&mine, b"x").unwrap();
        let a = clip(&db, &s, "{}");
        let m = mine.to_string_lossy().into_owned();
        db.conn.execute("UPDATE clips SET output_path=?1,source_path=?1 WHERE id=?2", params![m, a]).unwrap();
        delete(&db, &s, a).unwrap();
        assert!(mine.exists());
    }
}
