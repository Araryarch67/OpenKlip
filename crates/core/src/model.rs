//! Tipe domain dan status yang bisa diverifikasi.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Entri live yang sudah selesai (metadata publik, terpisah dari akses media).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceEntry {
    pub id: String,
    pub channel_id: String,
    pub title: String,
    pub views: Option<i64>,
    pub likes: Option<i64>,
    pub ended_at: Option<DateTime<Utc>>,
    pub duration_s: Option<f64>,
    /// `was_live`, `is_live`, `not_live`, dll. dari metadata.
    pub live_status: Option<String>,
    pub has_transcript: Option<bool>,
    pub verified: bool,
    /// Urutan di daftar kanal (0 = paling baru).
    pub list_index: i64,
}

impl SourceEntry {
    pub fn is_finished_live(&self) -> bool {
        match self.live_status.as_deref() {
            Some("was_live") | Some("post_live") => true,
            None => !self.verified, // belum diverifikasi: anggap mungkin
            _ => false,
        }
    }
}

macro_rules! status_enum {
    ($name:ident { $($variant:ident => $code:literal, $label:literal;)* }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $($variant),* }
        impl $name {
            pub fn code(self) -> &'static str { match self { $(Self::$variant => $code),* } }
            pub fn label(self) -> &'static str { match self { $(Self::$variant => $label),* } }
            pub fn parse(s: &str) -> Option<Self> { match s { $($code => Some(Self::$variant),)* _ => None } }
        }
    };
}

status_enum!(RunStatus {
    Scanning => "scanning", "Memindai";
    Selecting => "selecting", "Memilih kandidat";
    Planning => "planning", "Menyusun timeline";
    Rendering => "rendering", "Merender";
    ClipReady => "clip_ready", "Klip siap";
    Queued => "queued", "Diantrekan";
    Exhausted => "exhausted", "Kandidat habis";
    Failed => "failed", "Gagal";
    Interrupted => "interrupted", "Terputus";
    Waiting => "waiting_ai", "Menunggu AI";
});

impl RunStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::ClipReady | Self::Queued | Self::Exhausted | Self::Failed | Self::Interrupted | Self::Waiting)
    }
}

status_enum!(ClipStatus {
    Planned => "planned", "Timeline siap";
    Rendering => "rendering", "Merender";
    Ready => "ready", "Klip siap";
    Queued => "queued", "Diantrekan";
    Exported => "exported", "Diekspor lokal";
    Failed => "failed", "Gagal render";
    Waiting => "waiting_ai", "Menunggu AI";
    Imported => "imported", "Riwayat impor";
});

status_enum!(PublicationStatus {
    Queued => "queued", "Dalam antrean";
    Submitting => "submitting", "Mengirim";
    Submitted => "submitted", "Menunggu konfirmasi";
    WaitingQuota => "waiting_quota", "Menunggu kuota";
    RetryScheduled => "retry_scheduled", "Coba lagi terjadwal";
    NeedsCheck => "needs_check", "Perlu dicek";
    Published => "published", "Terbit";
    Failed => "failed", "Gagal permanen";
});

impl PublicationStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Published | Self::Failed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pool {
    Recent,
    Archive,
}

impl Pool {
    pub fn code(self) -> &'static str {
        match self {
            Pool::Recent => "recent",
            Pool::Archive => "archive",
        }
    }
}
