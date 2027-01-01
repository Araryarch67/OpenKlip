//! SQLite: migrasi skema dan akses data. Setiap perubahan status dicatat bersama waktu dan alasan.

use crate::config::Settings;
use crate::model::*;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    // v1
    r#"
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE app_state (key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE channels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    last_turn_at TEXT,
    last_scan_at TEXT,
    last_scan_error TEXT
);

CREATE TABLE sources (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL,
    title TEXT NOT NULL,
    views INTEGER,
    likes INTEGER,
    ended_at TEXT,
    duration_s REAL,
    live_status TEXT,
    has_transcript INTEGER,
    verified INTEGER NOT NULL DEFAULT 0,
    list_index INTEGER NOT NULL DEFAULT 0,
    first_seen_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_sources_channel ON sources(channel_id);

CREATE TABLE runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,              -- auto | manual
    status TEXT NOT NULL,
    reason TEXT,
    selected_source_id TEXT,
    selected_reason TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    finished_at TEXT
);

CREATE TABLE run_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id INTEGER NOT NULL REFERENCES runs(id),
    at TEXT NOT NULL,
    status TEXT NOT NULL,
    message TEXT NOT NULL
);

CREATE TABLE candidates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id INTEGER NOT NULL REFERENCES runs(id),
    source_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    pool TEXT NOT NULL,
    rank INTEGER NOT NULL,
    decision TEXT NOT NULL,          -- selected | rejected | skipped | not_tried
    reason TEXT NOT NULL,
    at TEXT NOT NULL
);
CREATE INDEX idx_candidates_run ON candidates(run_id);

CREATE TABLE source_usage (
    source_id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL,
    title_norm TEXT NOT NULL,
    ended_at TEXT,
    used_at TEXT NOT NULL,
    origin TEXT NOT NULL             -- openklip | import
);

CREATE TABLE clips (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id INTEGER REFERENCES runs(id),
    kind TEXT NOT NULL,              -- auto | manual | import
    source_id TEXT,
    channel_id TEXT,
    source_path TEXT,
    status TEXT NOT NULL,
    plan_json TEXT,
    output_path TEXT,
    duration_s REAL,
    title TEXT,
    description TEXT,
    hashtags TEXT,
    error TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE clip_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    clip_id INTEGER NOT NULL REFERENCES clips(id),
    at TEXT NOT NULL,
    status TEXT NOT NULL,
    message TEXT NOT NULL
);

CREATE TABLE publications (
    id TEXT PRIMARY KEY,
    clip_id INTEGER NOT NULL REFERENCES clips(id),
    platform TEXT NOT NULL,
    account TEXT NOT NULL,
    status TEXT NOT NULL,
    request_id TEXT,
    post_url TEXT,
    platform_post_id TEXT,
    retry_at TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    notified_at TEXT,
    submitted_at TEXT,
    confirmed_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (clip_id, platform, account)
);

CREATE TABLE publication_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    publication_id TEXT NOT NULL REFERENCES publications(id),
    at TEXT NOT NULL,
    status TEXT NOT NULL,
    message TEXT NOT NULL
);

CREATE TABLE metrics (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    publication_id TEXT NOT NULL REFERENCES publications(id),
    captured_at TEXT NOT NULL,
    views INTEGER,
    likes INTEGER,
    comments INTEGER,
    shares INTEGER,
    watch_time_s REAL
);
"#,
    // v2: dokumen edit, laporan SEO, dan mode animasi
    r#"
ALTER TABLE clips ADD COLUMN doc_json TEXT;
ALTER TABLE clips ADD COLUMN seo_json TEXT;
CREATE TABLE animations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idea TEXT NOT NULL,
    style TEXT,
    scenes INTEGER NOT NULL DEFAULT 5,
    status TEXT NOT NULL,            -- writing | review | rendering | ready | failed
    script_json TEXT,
    clip_id INTEGER REFERENCES clips(id),
    error TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE designs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    doc_json TEXT NOT NULL,
    thumb TEXT,
    template INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);
"#,
    // Catatan rinci automation. `cycle`: r<putaran> atau k<klip> untuk klip tanpa putaran.
    r#"
CREATE TABLE flow (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cycle TEXT NOT NULL,
    at TEXT NOT NULL,
    step TEXT NOT NULL,
    level TEXT NOT NULL,
    message TEXT NOT NULL
);
CREATE INDEX flow_cycle ON flow(cycle, id);
"#,
    // Mesin posting sendiri: akun, jadwal rutin, ide, pustaka. Token tidak disimpan di sini.
    r#"
CREATE TABLE accounts (
    id TEXT PRIMARY KEY,             -- yt:<kanal> | fb:<halaman> | ig:<akun>
    platform TEXT NOT NULL,
    name TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1,
    error TEXT,
    followers INTEGER,
    updated_at TEXT NOT NULL
);
CREATE TABLE slots (id INTEGER PRIMARY KEY AUTOINCREMENT, day INTEGER NOT NULL, hour INTEGER NOT NULL, minute INTEGER NOT NULL, UNIQUE(day,hour,minute));
CREATE TABLE ideas (id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE library (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, path TEXT NOT NULL, size INTEGER NOT NULL, created_at TEXT NOT NULL);
-- Diminta langsung oleh pengguna, jadi tetap dikirim walau posting otomatis mati.
ALTER TABLE publications ADD COLUMN by_user INTEGER NOT NULL DEFAULT 0;
"#,
    // Kabar views dan SEO. `key` menjaga satu kejadian hanya dikabarkan sekali.
    r#"
CREATE TABLE news (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    key TEXT NOT NULL UNIQUE,
    at TEXT NOT NULL,
    good INTEGER NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    tip TEXT NOT NULL DEFAULT '',
    clip_id INTEGER REFERENCES clips(id),
    seen INTEGER NOT NULL DEFAULT 0
);
"#,
    // Klip yang videonya sudah dihapus tetap tercatat supaya sumbernya tidak dipakai ulang dan riwayat posting utuh.
    "ALTER TABLE clips ADD COLUMN gone INTEGER NOT NULL DEFAULT 0;",
    // Automation yang membuatnya; kosong = satu automation bawaan.
    "ALTER TABLE runs ADD COLUMN automation TEXT NOT NULL DEFAULT ''; ALTER TABLE clips ADD COLUMN automation TEXT NOT NULL DEFAULT '';",
    // Revisi sebelum posting. Barisnya menyimpan keadaan klip SEBELUM diubah supaya bisa dikembalikan.
    r#"
CREATE TABLE revisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    clip_id INTEGER NOT NULL REFERENCES clips(id),
    at TEXT NOT NULL,
    by TEXT NOT NULL,                -- agent | manual
    status TEXT NOT NULL,            -- running | done | failed | undone
    note TEXT NOT NULL DEFAULT '',
    reply TEXT NOT NULL DEFAULT '',
    title TEXT, description TEXT, hashtags TEXT, output_path TEXT, duration_s REAL, doc_json TEXT,
    new_path TEXT
);
CREATE INDEX revisions_clip ON revisions(clip_id, id);
"#,
];

pub struct Db {
    pub conn: Connection,
}

fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn cycle(run: Option<i64>, clip: i64) -> String {
    run.map(|r| format!("r{r}")).unwrap_or_else(|| format!("k{clip}"))
}

pub fn normalize_title(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct UsageRecord {
    pub source_id: String,
    pub channel_id: String,
    pub title_norm: String,
    pub ended_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ClipRow {
    pub id: i64,
    pub run_id: Option<i64>,
    pub kind: String,
    pub source_id: Option<String>,
    pub channel_id: Option<String>,
    pub source_path: Option<String>,
    pub status: String,
    pub plan_json: Option<String>,
    pub output_path: Option<String>,
    pub duration_s: Option<f64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub hashtags: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PublicationRow {
    pub id: String,
    pub clip_id: i64,
    pub platform: String,
    pub account: String,
    pub status: String,
    pub request_id: Option<String>,
    pub post_url: Option<String>,
    pub retry_at: Option<DateTime<Utc>>,
    pub attempts: i64,
    pub last_error: Option<String>,
    pub notified_at: Option<String>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub platform_post_id: Option<String>,
    pub by_user: bool,
}

/// Akun medsos yang tersambung langsung. Tokennya hanya ada di penyimpanan kredensial.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AccountRow {
    pub id: String,
    pub platform: String,
    pub name: String,
    pub active: bool,
    pub error: Option<String>,
    pub followers: Option<i64>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let conn = Connection::open(path).with_context(|| format!("membuka {}", path.display()))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Db> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Db> {
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Db { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let version: i64 = self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate() {
            let v = i as i64 + 1;
            if v > version {
                let tx = self.conn.unchecked_transaction()?;
                tx.execute_batch(sql).with_context(|| format!("migrasi v{v}"))?;
                tx.pragma_update(None, "user_version", v)?;
                tx.commit()?;
            }
        }
        Ok(())
    }

    // ---------- settings / state ----------

    pub fn load_settings(&self) -> Result<Settings> {
        let raw: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key='app'", [], |r| r.get(0))
            .optional()?;
        Ok(match raw {
            Some(s) => serde_json::from_str(&s).unwrap_or_default(),
            None => Settings::default(),
        })
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key,value) VALUES('app',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [serde_json::to_string(s)?],
        )?;
        for c in &s.channels {
            self.conn.execute(
                "INSERT INTO channels(id,name) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET name=excluded.name",
                params![c.id, c.name],
            )?;
        }
        Ok(())
    }

    pub fn get_state(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM app_state WHERE key=?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_state(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO app_state(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---------- channels / sources ----------

    pub fn channel_turns(&self) -> Result<Vec<(String, Option<DateTime<Utc>>)>> {
        let mut st = self.conn.prepare("SELECT id, last_turn_at FROM channels")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn mark_channel_turn(&self, channel_id: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO channels(id,name,last_turn_at) VALUES(?1,?1,?2) ON CONFLICT(id) DO UPDATE SET last_turn_at=excluded.last_turn_at",
            params![channel_id, now()],
        )?;
        Ok(())
    }

    pub fn mark_channel_scan(&self, channel_id: &str, error: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO channels(id,name,last_scan_at,last_scan_error) VALUES(?1,?1,?2,?3)
             ON CONFLICT(id) DO UPDATE SET last_scan_at=excluded.last_scan_at, last_scan_error=excluded.last_scan_error",
            params![channel_id, now(), error],
        )?;
        Ok(())
    }

    /// Simpan entri. Data yang sudah terverifikasi tidak ditimpa oleh data daftar yang kurang lengkap.
    pub fn upsert_source(&self, e: &SourceEntry) -> Result<()> {
        let t = now();
        self.conn.execute(
            "INSERT INTO sources(id,channel_id,title,views,likes,ended_at,duration_s,live_status,has_transcript,verified,list_index,first_seen_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12)
             ON CONFLICT(id) DO UPDATE SET
               title=excluded.title,
               views=COALESCE(excluded.views, views),
               likes=COALESCE(excluded.likes, likes),
               ended_at=COALESCE(excluded.ended_at, ended_at),
               duration_s=COALESCE(excluded.duration_s, duration_s),
               live_status=COALESCE(excluded.live_status, live_status),
               has_transcript=COALESCE(excluded.has_transcript, has_transcript),
               verified=MAX(verified, excluded.verified),
               list_index=excluded.list_index,
               updated_at=excluded.updated_at",
            params![
                e.id, e.channel_id, e.title, e.views, e.likes, e.ended_at, e.duration_s,
                e.live_status, e.has_transcript, e.verified, e.list_index, t
            ],
        )?;
        Ok(())
    }

    pub fn sources_for_channel(&self, channel_id: &str) -> Result<Vec<SourceEntry>> {
        let mut st = self.conn.prepare(
            "SELECT id,channel_id,title,views,likes,ended_at,duration_s,live_status,has_transcript,verified,list_index
             FROM sources WHERE channel_id=?1 ORDER BY list_index",
        )?;
        let rows = st.query_map([channel_id], row_to_source)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn source(&self, id: &str) -> Result<Option<SourceEntry>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id,channel_id,title,views,likes,ended_at,duration_s,live_status,has_transcript,verified,list_index
                 FROM sources WHERE id=?1",
                [id],
                row_to_source,
            )
            .optional()?)
    }

    // ---------- usage / dedupe ----------

    pub fn usage_records(&self) -> Result<Vec<UsageRecord>> {
        let mut st = self
            .conn
            .prepare("SELECT source_id, channel_id, title_norm, ended_at FROM source_usage")?;
        let rows = st.query_map([], |r| {
            Ok(UsageRecord { source_id: r.get(0)?, channel_id: r.get(1)?, title_norm: r.get(2)?, ended_at: r.get(3)? })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn record_usage(&self, e: &SourceEntry, origin: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO source_usage(source_id,channel_id,title_norm,ended_at,used_at,origin) VALUES(?1,?2,?3,?4,?5,?6)",
            params![e.id, e.channel_id, normalize_title(&e.title), e.ended_at, now(), origin],
        )?;
        Ok(())
    }

    // ---------- runs ----------

    pub fn create_run(&self, kind: &str) -> Result<i64> {
        let t = now();
        self.conn.execute(
            "INSERT INTO runs(kind,status,started_at) VALUES(?1,?2,?3)",
            params![kind, RunStatus::Scanning.code(), t],
        )?;
        let id = self.conn.last_insert_rowid();
        self.run_event(id, RunStatus::Scanning, "Putaran dimulai")?;
        Ok(id)
    }

    pub fn set_run_status(&self, run_id: i64, status: RunStatus, reason: &str) -> Result<()> {
        let finished = if status.is_terminal() { Some(now()) } else { None };
        self.conn.execute(
            "UPDATE runs SET status=?2, reason=?3, finished_at=COALESCE(?4, finished_at) WHERE id=?1",
            params![run_id, status.code(), reason, finished],
        )?;
        self.run_event(run_id, status, reason)
    }

    /// Catat satu baris automation. `level`: mulai, info, ok, salah.
    pub fn flow(&self, cycle: &str, step: &str, level: &str, message: &str) -> Result<()> {
        self.conn.execute("INSERT INTO flow(cycle,at,step,level,message) VALUES(?1,?2,?3,?4,?5)", params![cycle, now(), step, level, message])?;
        // Cukup untuk ratusan putaran terakhir.
        if self.conn.last_insert_rowid() % 500 == 0 {
            self.conn.execute("DELETE FROM flow WHERE id < (SELECT MAX(id) FROM flow) - 40000", [])?;
        }
        Ok(())
    }

    pub fn run_event(&self, run_id: i64, status: RunStatus, message: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO run_events(run_id,at,status,message) VALUES(?1,?2,?3,?4)",
            params![run_id, now(), status.code(), message],
        )?;
        Ok(())
    }

    pub fn set_run_selection(&self, run_id: i64, source_id: &str, reason: &str, attempts: u32) -> Result<()> {
        self.conn.execute(
            "UPDATE runs SET selected_source_id=?2, selected_reason=?3, attempts=?4 WHERE id=?1",
            params![run_id, source_id, reason, attempts],
        )?;
        Ok(())
    }

    pub fn set_run_attempts(&self, run_id: i64, attempts: u32) -> Result<()> {
        self.conn.execute("UPDATE runs SET attempts=?2 WHERE id=?1", params![run_id, attempts])?;
        Ok(())
    }

    pub fn add_candidate(
        &self, run_id: i64, e: &SourceEntry, pool: Pool, rank: usize, decision: &str, reason: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO candidates(run_id,source_id,channel_id,pool,rank,decision,reason,at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![run_id, e.id, e.channel_id, pool.code(), rank as i64, decision, reason, now()],
        )?;
        Ok(())
    }

    /// Putaran yang belum selesai saat aplikasi berhenti.
    pub fn run_automation(&self, run: i64) -> Result<String> {
        Ok(self.conn.query_row("SELECT automation FROM runs WHERE id=?1", [run], |r| r.get(0))?)
    }

    /// Klip yang dibuat automation ini sejak `since`, tanpa yang gagal.
    pub fn clips_since(&self, automation: &str, since: DateTime<Utc>) -> Result<u32> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM clips WHERE automation=?1 AND created_at>=?2 AND status!='failed'", params![automation, since], |r| r.get(0))?)
    }

    pub fn clip_automation(&self, clip: i64) -> Result<String> {
        Ok(self.conn.query_row("SELECT automation FROM clips WHERE id=?1", [clip], |r| r.get(0))?)
    }

    pub fn unfinished_runs(&self) -> Result<Vec<(i64, String)>> {
        let mut st = self.conn.prepare(
            "SELECT id, status FROM runs WHERE status NOT IN ('clip_ready','queued','exhausted','failed','interrupted','waiting_ai')",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---------- clips ----------

    #[allow(clippy::too_many_arguments)]
    pub fn create_clip(
        &self, run_id: Option<i64>, kind: &str, source_id: Option<&str>, channel_id: Option<&str>,
        source_path: Option<&str>, plan_json: &str,
    ) -> Result<i64> {
        let t = now();
        self.conn.execute(
            "INSERT INTO clips(run_id,kind,source_id,channel_id,source_path,status,plan_json,created_at,updated_at,automation)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?8,COALESCE((SELECT automation FROM runs WHERE id=?1),''))",
            params![run_id, kind, source_id, channel_id, source_path, ClipStatus::Planned.code(), plan_json, t],
        )?;
        let id = self.conn.last_insert_rowid();
        self.clip_event(id, ClipStatus::Planned, "Timeline tervalidasi")?;
        Ok(id)
    }

    pub fn set_clip_status(&self, clip_id: i64, status: ClipStatus, message: &str) -> Result<()> {
        let err = if status == ClipStatus::Failed { Some(message) } else { None };
        self.conn.execute(
            "UPDATE clips SET status=?2, error=COALESCE(?3, error), updated_at=?4 WHERE id=?1",
            params![clip_id, status.code(), err, now()],
        )?;
        self.clip_event(clip_id, status, message)
    }

    pub fn set_clip_output(
        &self, clip_id: i64, path: &str, duration: f64, title: &str, description: &str, hashtags: &str,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE clips SET error=NULL, output_path=?2, duration_s=?3, title=?4, description=?5, hashtags=?6, updated_at=?7 WHERE id=?1",
            params![clip_id, path, duration, title, description, hashtags, now()],
        )?;
        self.check_brief(clip_id)
    }

    pub fn clip_event(&self, clip_id: i64, status: ClipStatus, message: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO clip_events(clip_id,at,status,message) VALUES(?1,?2,?3,?4)",
            params![clip_id, now(), status.code(), message],
        )?;
        Ok(())
    }

    pub fn clip(&self, id: i64) -> Result<Option<ClipRow>> {
        Ok(self
            .conn
            .query_row(&format!("{CLIP_SELECT} WHERE id=?1"), [id], row_to_clip)
            .optional()?)
    }

    pub fn last_clip(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COALESCE(MAX(id), 0) FROM clips", [], |r| r.get(0))?)
    }

    pub fn clips_with_status(&self, status: ClipStatus) -> Result<Vec<ClipRow>> {
        let mut st = self.conn.prepare(&format!("{CLIP_SELECT} WHERE status=?1"))?;
        let rows = st.query_map([status.code()], row_to_clip)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---------- publications ----------

    /// Buat tugas publikasi idempoten: kombinasi klip+platform+akun hanya satu.
    pub fn ensure_publication(&self, clip_id: i64, platform: &str, account: &str) -> Result<String> {
        if let Some(id) = self
            .conn
            .query_row(
                "SELECT id FROM publications WHERE clip_id=?1 AND platform=?2 AND account=?3",
                params![clip_id, platform, account],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let t = now();
        self.conn.execute(
            "INSERT INTO publications(id,clip_id,platform,account,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?6)",
            params![id, clip_id, platform, account, PublicationStatus::Queued.code(), t],
        )?;
        self.publication_event(&id, PublicationStatus::Queued, "Masuk antrean")?;
        Ok(id)
    }

    pub fn publication(&self, id: &str) -> Result<Option<PublicationRow>> {
        Ok(self
            .conn
            .query_row(&format!("{PUB_SELECT} WHERE id=?1"), [id], row_to_pub)
            .optional()?)
    }

    pub fn publications_with_status(&self, statuses: &[PublicationStatus]) -> Result<Vec<PublicationRow>> {
        let list = statuses.iter().map(|s| format!("'{}'", s.code())).collect::<Vec<_>>().join(",");
        let mut st = self
            .conn
            .prepare(&format!("{PUB_SELECT} WHERE status IN ({list}) ORDER BY created_at"))?;
        let rows = st.query_map([], row_to_pub)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn publications_for_clip(&self, clip_id: i64) -> Result<Vec<PublicationRow>> {
        let mut st = self.conn.prepare(&format!("{PUB_SELECT} WHERE clip_id=?1"))?;
        let rows = st.query_map([clip_id], row_to_pub)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Transisi status. Status `published` tidak pernah bisa ditimpa (cegah pengiriman ulang).
    pub fn update_publication(&self, id: &str, u: &PubUpdate) -> Result<bool> {
        let t = now();
        let changed = self.conn.execute(
            "UPDATE publications SET
               status=?2,
               request_id=COALESCE(?3, request_id),
               post_url=COALESCE(?4, post_url),
               platform_post_id=COALESCE(?5, platform_post_id),
               retry_at=?6,
               last_error=?7,
               attempts=attempts + ?8,
               submitted_at=CASE WHEN ?9 THEN ?10 ELSE submitted_at END,
               confirmed_at=CASE WHEN ?2='published' THEN ?10 ELSE confirmed_at END,
               updated_at=?10
             WHERE id=?1 AND status <> 'published'",
            params![
                id, u.status.code(), u.request_id, u.post_url, u.platform_post_id, u.retry_at,
                u.error, u.attempt as i64, u.mark_submitted, t
            ],
        )?;
        if changed > 0 {
            self.publication_event(id, u.status, &u.message)?;
            let (run, clip, platform): (Option<i64>, i64, String) = self.conn.query_row(
                "SELECT c.run_id, c.id, p.platform FROM publications p JOIN clips c ON c.id=p.clip_id WHERE p.id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            let level = match u.status {
                PublicationStatus::Published => "ok",
                PublicationStatus::Failed | PublicationStatus::NeedsCheck => "salah",
                _ => "info",
            };
            let link = u.post_url.as_deref().map(|l| format!(" {l}")).unwrap_or_default();
            self.flow(&cycle(run, clip), "posting", level, &format!("{}: {}{link}", crate::publish::platform_label(&platform), u.message))?;
        }
        Ok(changed > 0)
    }

    /// Tandai notifikasi terkirim. Mengembalikan `true` hanya sekali per publikasi.
    pub fn release_auth_holds(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE publications SET retry_at=NULL, last_error=NULL
             WHERE status='queued' AND (last_error LIKE '%OpenPost 401%' OR last_error LIKE 'Sesi OpenPost%')",
            [],
        )?;
        Ok(())
    }

    pub fn claim_notification(&self, id: &str) -> Result<bool> {
        let n = self.conn.execute(
            "UPDATE publications SET notified_at=?2 WHERE id=?1 AND status='published' AND notified_at IS NULL",
            params![id, now()],
        )?;
        Ok(n == 1)
    }

    pub fn publication_event(&self, id: &str, status: PublicationStatus, message: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO publication_events(publication_id,at,status,message) VALUES(?1,?2,?3,?4)",
            params![id, now(), status.code(), message],
        )?;
        Ok(())
    }

    // ---------- akun ----------

    pub fn accounts(&self) -> Result<Vec<AccountRow>> {
        let mut st = self.conn.prepare("SELECT id,platform,name,active,error,followers FROM accounts ORDER BY CASE platform WHEN 'youtube' THEN 0 WHEN 'facebook' THEN 1 ELSE 2 END, name")?;
        let rows = st.query_map([], |r| Ok(AccountRow { id: r.get(0)?, platform: r.get(1)?, name: r.get(2)?, active: r.get(3)?, error: r.get(4)?, followers: r.get(5)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn account(&self, id: &str) -> Result<Option<AccountRow>> {
        Ok(self.accounts()?.into_iter().find(|a| a.id == id))
    }

    /// Simpan akun yang baru (disambung ulang) dan lepaskan kirimannya yang tertahan.
    pub fn save_account(&self, a: &AccountRow) -> Result<()> {
        self.conn.execute(
            "INSERT INTO accounts(id,platform,name,active,error,followers,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(id) DO UPDATE SET name=?3, active=?4, error=?5, followers=COALESCE(?6,followers), updated_at=?7",
            params![a.id, a.platform, a.name, a.active, a.error, a.followers, now()],
        )?;
        self.conn.execute("UPDATE publications SET retry_at=NULL WHERE account=?1 AND last_error IS NOT NULL AND status IN ('queued','submitting','submitted')", [&a.id])?;
        Ok(())
    }

    pub fn account_error(&self, id: &str, e: &str) -> Result<()> {
        self.conn.execute("UPDATE accounts SET active=0, error=?2, updated_at=?3 WHERE id=?1", params![id, e, now()])?;
        Ok(())
    }

    pub fn delete_account(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM accounts WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn post_known(&self, platform_id: &str) -> Result<bool> {
        Ok(self.conn.query_row("SELECT EXISTS(SELECT 1 FROM publications WHERE platform_post_id=?1)", [platform_id], |r| r.get(0))?)
    }

    /// Jadwalkan pemeriksaan berikutnya tanpa mencatat perubahan status.
    pub fn touch_publication(&self, id: &str, next: DateTime<Utc>) -> Result<()> {
        self.conn.execute(
            "UPDATE publications SET retry_at=?2 WHERE id=?1 AND status NOT IN ('published','failed')",
            params![id, next],
        )?;
        Ok(())
    }

    // ---------- dokumen edit, SEO, animasi ----------

    pub fn set_clip_doc(&self, id: i64, doc: &crate::editor::Doc) -> Result<()> {
        self.conn.execute("UPDATE clips SET doc_json=?2, updated_at=?3 WHERE id=?1", params![id, serde_json::to_string(doc)?, now()])?;
        self.check_brief(id)
    }

    pub fn clip_doc(&self, id: i64) -> Result<Option<crate::editor::Doc>> {
        let raw: Option<String> = self.conn.query_row("SELECT doc_json FROM clips WHERE id=?1", [id], |r| r.get(0)).optional()?.flatten();
        Ok(raw.map(|r| serde_json::from_str(&r)).transpose()?)
    }

    pub fn set_clip_seo(&self, id: i64, report: &crate::seo::Report) -> Result<()> {
        crate::news::seo(self, id, report)?;
        self.conn.execute("UPDATE clips SET seo_json=?2 WHERE id=?1", params![id, serde_json::to_string(report)?])?;
        Ok(())
    }

    pub fn set_clip_copy(&self, id: i64, title: &str, description: &str, hashtags: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE clips SET title=?2, description=?3, hashtags=?4, updated_at=?5 WHERE id=?1",
            params![id, title, description, hashtags, now()],
        )?;
        self.check_brief(id)
    }

    /// Cocokkan ulang klip dengan brief-nya setiap isinya berubah.
    pub fn check_brief(&self, id: i64) -> Result<()> {
        type Row = (String, Option<String>, Option<f64>, Option<String>, Option<String>, Option<String>);
        let r: Option<Row> = self.conn.query_row(
            "SELECT json_extract(plan_json,'$.brief'),doc_json,duration_s,title,description,hashtags FROM clips WHERE id=?1 AND json_extract(plan_json,'$.brief') IS NOT NULL",
            [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        ).optional()?;
        let Some((b, Some(doc), Some(sec), title, desc, tags)) = r else { return Ok(()) };
        let (b, doc): (crate::brief::Brief, crate::editor::Doc) = (serde_json::from_str(&b)?, serde_json::from_str(&doc)?);
        let l = b.check(&doc, sec, &title.unwrap_or_default(), &desc.unwrap_or_default(), &tags.unwrap_or_default());
        self.conn.execute("UPDATE clips SET plan_json=json_set(plan_json,'$.brief_checks',json(?2)) WHERE id=?1", params![id, serde_json::to_string(&l)?])?;
        Ok(())
    }

    /// "Coba lagi" oleh pengguna. Publikasi yang sudah ada di OpenPost dicek dulu statusnya, tidak dibuat ulang.
    pub fn requeue_publication(&self, id: &str) -> Result<bool> {
        let t = now();
        let n = self.conn.execute(
            "UPDATE publications SET
               -- Yang ditolak dikirim dari awal; yang belum pasti tetap dicocokkan dulu dengan penandanya.
               request_id=CASE WHEN (status='failed' AND substr(account,1,3) IN ('yt:','fb:','ig:')) OR request_id='sekali' THEN NULL ELSE request_id END,
               platform_post_id=CASE WHEN status='failed' AND substr(account,1,3) IN ('yt:','fb:','ig:') THEN NULL ELSE platform_post_id END,
               submitted_at=CASE WHEN status='failed' THEN NULL ELSE submitted_at END,
               status=CASE WHEN request_id IS NULL THEN 'queued' ELSE 'retry_scheduled' END,
               attempts=0, retry_at=NULL, last_error=NULL, updated_at=?2
             WHERE id=?1 AND status IN ('failed','waiting_quota','retry_scheduled','needs_check') AND (SELECT gone FROM clips WHERE id=clip_id)=0",
            params![id, t],
        )?;
        if n > 0 {
            self.publication_event(id, PublicationStatus::RetryScheduled, "Dicoba lagi oleh pengguna")?;
        }
        Ok(n > 0)
    }

    pub fn create_animation(&self, idea: &str, style: Option<&str>, scenes: usize) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO animations(idea,style,scenes,status,created_at,updated_at) VALUES(?1,?2,?3,'writing',?4,?4)",
            params![idea, style, scenes as i64, now()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn set_animation(&self, id: i64, status: &str, script: Option<&crate::anim::Script>, clip: Option<i64>, error: Option<&str>) -> Result<()> {
        let s = script.map(serde_json::to_string).transpose()?;
        self.conn.execute(
            "UPDATE animations SET status=?2, script_json=COALESCE(?3,script_json), clip_id=COALESCE(?4,clip_id), error=?5, updated_at=?6 WHERE id=?1",
            params![id, status, s, clip, error, now()],
        )?;
        Ok(())
    }

    /// (ide, gaya, jumlah adegan, naskah)
    pub fn animation(&self, id: i64) -> Result<(String, Option<String>, usize, Option<crate::anim::Script>)> {
        let (i, st, n, s): (String, Option<String>, i64, Option<String>) = self.conn.query_row(
            "SELECT idea,style,scenes,script_json FROM animations WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        Ok((i, st, n as usize, s.map(|s| serde_json::from_str(&s)).transpose()?))
    }

    pub fn save_design(&self, id: Option<i64>, title: &str, doc: &str, thumb: Option<&str>, template: bool) -> Result<i64> {
        if let Some(i) = id {
            let n = self.conn.execute(
                "UPDATE designs SET title=?2, doc_json=?3, thumb=COALESCE(?4,thumb), updated_at=?5 WHERE id=?1",
                params![i, title, doc, thumb, now()],
            )?;
            if n > 0 {
                return Ok(i);
            }
        }
        self.conn.execute(
            "INSERT INTO designs(title,doc_json,thumb,template,updated_at) VALUES(?1,?2,?3,?4,?5)",
            params![title, doc, thumb, template, now()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Sumber yang baru saja dicoba dan gagal, agar tidak diulang tiap putaran.
    pub fn recently_rejected(&self, since: DateTime<Utc>) -> Result<std::collections::HashSet<String>> {
        let mut st = self.conn.prepare("SELECT DISTINCT source_id FROM candidates WHERE decision='rejected' AND at>=?1")?;
        let rows = st.query_map([since], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Publikasi terbit beserta kanal dan waktu konfirmasinya.
    pub fn published_for_metrics(&self) -> Result<Vec<(PublicationRow, String, DateTime<Utc>)>> {
        let mut out = vec![];
        for p in self.publications_with_status(&[PublicationStatus::Published])? {
            let r: Option<(Option<String>, Option<DateTime<Utc>>)> = self.conn.query_row(
                "SELECT c.channel_id, p.confirmed_at FROM publications p JOIN clips c ON c.id=p.clip_id WHERE p.id=?1", [&p.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ).optional()?;
            if let Some((ch, Some(at))) = r {
                out.push((p, ch.unwrap_or_default(), at));
            }
        }
        Ok(out)
    }

    pub fn metric_rows(&self) -> Result<Vec<crate::analytics::MetricRow>> {
        let mut st = self.conn.prepare(
            "SELECT p.platform, COALESCE(c.channel_id,''), p.confirmed_at, m.captured_at, m.views, m.likes, m.comments, m.shares, m.watch_time_s, p.id, COALESCE(json_extract(c.plan_json,'$.opening'),'')
             FROM metrics m JOIN publications p ON p.id=m.publication_id JOIN clips c ON c.id=p.clip_id WHERE p.confirmed_at IS NOT NULL",
        )?;
        let rows = st.query_map([], |r| {
            Ok(crate::analytics::MetricRow {
                publication_id: r.get(9)?, opening: r.get(10)?, platform: r.get(0)?, channel_id: r.get(1)?, published_at: r.get(2)?,
                sample: crate::analytics::MetricSample {
                    captured_at: r.get(3)?, views: r.get(4)?, likes: r.get(5)?, comments: r.get(6)?, shares: r.get(7)?, watch_time_s: r.get(8)?,
                },
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Gaya pembuka klip otomatis terbaru.
    pub fn recent_openings(&self, n: usize) -> Result<Vec<String>> {
        let mut st = self.conn.prepare("SELECT json_extract(plan_json,'$.opening') AS o FROM clips WHERE o<>'' ORDER BY id DESC LIMIT ?1")?;
        let rows = st.query_map([n], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn metric_times(&self, pub_id: &str) -> Result<Vec<DateTime<Utc>>> {
        let mut st = self.conn.prepare("SELECT captured_at FROM metrics WHERE publication_id=?1")?;
        let rows = st.query_map([pub_id], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn add_metrics(&self, pub_id: &str, m: &crate::analytics::MetricSample) -> Result<()> {
        self.conn.execute(
            "INSERT INTO metrics(publication_id,captured_at,views,likes,comments,shares,watch_time_s) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![pub_id, m.captured_at, m.views, m.likes, m.comments, m.shares, m.watch_time_s],
        )?;
        crate::news::views(self, pub_id)
    }
}

#[derive(Debug, Clone)]
pub struct PubUpdate {
    pub status: PublicationStatus,
    pub message: String,
    pub request_id: Option<String>,
    pub post_url: Option<String>,
    pub platform_post_id: Option<String>,
    pub retry_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub attempt: bool,
    pub mark_submitted: bool,
}

impl PubUpdate {
    pub fn new(status: PublicationStatus, message: impl Into<String>) -> Self {
        PubUpdate {
            status,
            message: message.into(),
            request_id: None,
            post_url: None,
            platform_post_id: None,
            retry_at: None,
            error: None,
            attempt: false,
            mark_submitted: false,
        }
    }
}

const CLIP_SELECT: &str = "SELECT id,run_id,kind,source_id,channel_id,source_path,status,plan_json,output_path,duration_s,title,description,hashtags,error,created_at FROM clips";
const PUB_SELECT: &str = "SELECT id,clip_id,platform,account,status,request_id,post_url,retry_at,attempts,last_error,notified_at,submitted_at,platform_post_id,by_user FROM publications";

fn row_to_source(r: &rusqlite::Row) -> rusqlite::Result<SourceEntry> {
    Ok(SourceEntry {
        id: r.get(0)?,
        channel_id: r.get(1)?,
        title: r.get(2)?,
        views: r.get(3)?,
        likes: r.get(4)?,
        ended_at: r.get(5)?,
        duration_s: r.get(6)?,
        live_status: r.get(7)?,
        has_transcript: r.get(8)?,
        verified: r.get(9)?,
        list_index: r.get(10)?,
    })
}

fn row_to_clip(r: &rusqlite::Row) -> rusqlite::Result<ClipRow> {
    Ok(ClipRow {
        id: r.get(0)?,
        run_id: r.get(1)?,
        kind: r.get(2)?,
        source_id: r.get(3)?,
        channel_id: r.get(4)?,
        source_path: r.get(5)?,
        status: r.get(6)?,
        plan_json: r.get(7)?,
        output_path: r.get(8)?,
        duration_s: r.get(9)?,
        title: r.get(10)?,
        description: r.get(11)?,
        hashtags: r.get(12)?,
        error: r.get(13)?,
        created_at: r.get(14)?,
    })
}

fn row_to_pub(r: &rusqlite::Row) -> rusqlite::Result<PublicationRow> {
    Ok(PublicationRow {
        id: r.get(0)?,
        clip_id: r.get(1)?,
        platform: r.get(2)?,
        account: r.get(3)?,
        status: r.get(4)?,
        request_id: r.get(5)?,
        post_url: r.get(6)?,
        retry_at: r.get(7)?,
        attempts: r.get(8)?,
        last_error: r.get(9)?,
        notified_at: r.get(10)?,
        submitted_at: r.get(11)?,
        platform_post_id: r.get(12)?,
        by_user: r.get(13)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_and_publication_idempotency() {
        let db = Db::open_in_memory().unwrap();
        let clip = db.create_clip(None, "auto", Some("abc"), Some("windah"), None, "{}").unwrap();
        let a = db.ensure_publication(clip, "youtube", "main").unwrap();
        let b = db.ensure_publication(clip, "youtube", "main").unwrap();
        assert_eq!(a, b);
        let mut u = PubUpdate::new(PublicationStatus::Published, "ok");
        u.post_url = Some("https://y/1".into());
        assert!(db.update_publication(&a, &u).unwrap());
        // published tidak bisa ditimpa
        assert!(!db.update_publication(&a, &PubUpdate::new(PublicationStatus::Queued, "x")).unwrap());
        assert_eq!(db.publication(&a).unwrap().unwrap().status, "published");
        assert!(db.claim_notification(&a).unwrap());
        assert!(!db.claim_notification(&a).unwrap());
    }

    /// Suntingan yang sudah diekspor harus terbaca persis sama. Kalau angkanya bergeser sedikit,
    /// editor mengira masih ada yang belum diekspor dan agent tidak bisa membuka klip lain.
    #[test]
    fn clip_doc_survives_saving_exactly() {
        let db = Db::open_in_memory().unwrap();
        let clip = db.create_clip(None, "manual", None, None, None, "{}").unwrap();
        let mut doc = crate::editor::Doc { markers: vec![1.9333333333333331, 0.9666666666666668, 0.23333333333333336], ..Default::default() };
        doc.markers.extend((1..5000).map(|i| f64::from(i) / 30.0 - f64::from(i % 97) / 7.0));
        db.set_clip_doc(clip, &doc).unwrap();
        assert!(db.clip_doc(clip).unwrap().as_ref() == Some(&doc));
    }
}
