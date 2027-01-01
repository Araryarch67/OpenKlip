//! Pengaturan aplikasi. Disimpan sebagai JSON di tabel `settings` (kunci `app`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChannelRule {
    /// Semua live selesai boleh dipakai.
    General,
    /// Khusus tutorial serangan Clash of Clans yang memperlihatkan langkah dan hasil tiga bintang.
    CocAttackTutorial,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaPolicy {
    /// Hanya media yang sudah ada di pustaka lokal (`<media_library>/<source_id>.*`).
    LocalOnly,
    /// Kanal sudah memberi izin; potongan media boleh diambil lewat yt-dlp.
    YtDlpAllowed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelConfig {
    /// ID stabil, mis. `windah`.
    pub id: String,
    pub name: String,
    /// URL tab live kanal, mis. `https://www.youtube.com/@windahbasudara/streams`.
    pub url: String,
    pub rule: ChannelRule,
    pub media_policy: MediaPolicy,
    pub enabled: bool,
    #[serde(default)]
    pub hashtags: Vec<String>,
    /// Letak kamera wajah di layar: ``, `kiri_atas`, `kanan_atas`, `kiri_bawah`, `kanan_bawah`. Dipakai untuk close-up reaksi.
    #[serde(default)]
    pub facecam: String,
}

/// Awalan ID untuk sumber berupa topik (misalnya "Prabowo"), bukan satu channel.
pub const TOPIC: &str = "topik:";

impl ChannelConfig {
    pub fn is_topic(&self) -> bool {
        self.id.starts_with(TOPIC)
    }
}

/// Satu automation: ambil dari channel ini, kirim ke akun ini. Putaran berjalan bergantian antar-automation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub channels: Vec<String>,
    pub accounts: Vec<String>,
    pub enabled: bool,
    /// Hari jalannya, 1 = Senin sampai 7 = Minggu. Kosong = setiap hari.
    pub days: Vec<u8>,
    /// Jam mulai dan selesai (`18:30`) menurut jam komputer. Kosong = sepanjang hari.
    pub from: String,
    pub until: String,
    /// Paling banyak klip per hari; 0 = tanpa batas.
    pub per_day: u32,
}

/// Versi lama menyimpan satu akun per platform sebagai teks.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Vec<String>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Ids {
        One(String),
        Many(Vec<String>),
    }
    Ok(BTreeMap::<String, Ids>::deserialize(d)?.into_iter().map(|(k, v)| (k, match v { Ids::One(s) => vec![s], Ids::Many(l) => l })).collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub channels: Vec<ChannelConfig>,
    pub schedule_minutes: u32,
    pub schedule_enabled: bool,
    pub output_dir: PathBuf,
    pub work_dir: PathBuf,
    pub media_library_dir: PathBuf,
    pub ffmpeg_path: String,
    pub ffprobe_path: String,
    pub ytdlp_path: String,
    /// Template perintah VoxCPM2. Placeholder: `{text_file}`, `{text}`, `{output}`.
    pub voxcpm_command: String,
    /// Template perintah perencana timeline (mis. skrip LLM). Placeholder: `{input}`, `{output}`.
    /// Kosong = perencana heuristik bawaan.
    pub planner_command: String,
    /// `filmcraft-cli` (server MCP lewat stdio) yang menyunting klip.
    pub filmcraft_path: String,
    /// `bawaan` = mesin OpenKlip (FFmpeg); `filmcraft` = klip sederhana disunting lewat MCP FilmCraft.
    pub renderer: String,
    /// Template perintah renderer EtaKlip (adaptor sementara). Placeholder: `{job}`, `{output}`.
    /// Bila diisi, dipakai menggantikan FilmCraft/FFmpeg.
    pub etaklip_renderer_command: String,
    /// Minta CLI AI memilih momen; tanpa AI dipakai perencana heuristik.
    pub ai_planner: bool,
    /// CLI AI untuk naskah dan adegan: `auto`, `claude`, `codex`, `antigravity`.
    pub ai_tool: String,
    pub claude_path: String,
    pub codex_path: String,
    /// CLI Antigravity.
    pub antigravity_path: String,
    pub skills_dir: PathBuf,
    /// `whisper-cli` dari whisper.cpp untuk teks otomatis.
    pub whisper_path: String,
    pub watermark_text: String,
    pub outro_text: String,
    /// Nama di label penutup; kosong = tanpa label.
    pub outro_brand: String,
    /// Gaya penutup, `acak`, atau `polos`.
    pub outro_style: String,
    /// Efek suara di akhir klip: `acak`, kosong, nama bawaan, atau nama berkas di folder `efek-suara`.
    pub end_sfx: String,
    /// Musik latar video panjang: lokasi berkas, kosong = tanpa musik.
    pub long_music: String,
    /// Buat video panjang otomatis tiap sekian klip baru; 0 = tidak.
    pub long_every: u32,
    /// Panjang minimal video panjang dalam menit.
    pub long_minutes: u32,
    pub watermark_path: String,
    pub outro_path: String,
    /// `openklip` = posting langsung dari komputer ini; `openpost` = lewat server OpenPost.
    pub posting_engine: String,
    /// Akun mesin sendiri yang dipakai klip otomatis: `youtube` → daftar ID akun.
    #[serde(deserialize_with = "one_or_many")]
    pub accounts: BTreeMap<String, Vec<String>>,
    /// Bila satu platform punya beberapa akun: `semua` mendapat klipnya, atau `giliran` satu klip satu akun.
    pub account_mode: String,
    /// Kosong = satu automation: semua channel aktif ke akun di atas.
    pub automations: Vec<Automation>,
    /// Automation yang sedang memakai pengaturan ini; tidak pernah disimpan.
    #[serde(skip)]
    pub automation: String,
    /// Brief kampanye untuk klip yang sedang dibuat; tidak pernah disimpan ke pengaturan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brief: Option<crate::brief::Brief>,
    /// Alamat instance OpenPost (lokal atau hosted), tanpa garis miring di akhir.
    pub openpost_url: String,
    pub openpost_workspace_id: String,
    /// Akun OpenPost yang dipakai per platform: `youtube` → ID akun.
    pub openpost_accounts: BTreeMap<String, String>,
    /// Privasi unggahan YouTube: public, unlisted, private.
    pub youtube_privacy: String,
    /// Kategori YouTube (20 = Gaming).
    pub youtube_category_id: String,
    pub platforms: Vec<String>,
    /// Lewati revisi: klip yang selesai langsung diposting. `false` = klip menunggu ditonton dan disetujui dulu.
    pub publishing_enabled: bool,
    pub max_attempts_per_run: u32,
    pub recent_window_hours: i64,
    pub entries_per_channel: u32,
    pub duplicate_title_window_hours: i64,
    pub min_content_seconds: f64,
    pub max_content_seconds: f64,
    pub target_content_seconds: f64,
    pub quota_retry_minutes: i64,
    pub analytics_min_sample: u32,
    /// Riset kata kunci dari metadata publik YouTube untuk membantu judul dan hashtag.
    pub seo_research_enabled: bool,
    /// Letak saran.md, diisi mesin saat berjalan. Kosong = tidak dipakai.
    #[serde(skip)]
    pub advice_path: PathBuf,
    /// Menutup jendela hanya menyembunyikannya ke area ikon sistem.
    pub tray: bool,
    /// Unduh dan pasang versi baru sendiri.
    pub auto_update: bool,
    /// Remote dari HP lewat jaringan rumah.
    pub phone: bool,
    pub tray_told: bool,
    /// Ucapan selamat dan peringatan soal views dan SEO.
    pub news: bool,
    /// Gaya teks buatan pengguna: `{id, name, text, props}` seperti template bawaan.
    pub text_styles: Vec<serde_json::Value>,
    /// Panduan awal sudah selesai.
    pub setup_done: bool,
    /// Automation yang boleh berjalan bersamaan.
    pub parallel_runs: u32,
    /// Batas video per akun; 0 = tanpa batas.
    pub posts_per_hour: u32,
    pub posts_per_day: u32,
    /// Klip otomatis menunggu jam yang terbukti lebih ramai.
    pub best_hours: bool,
    /// Setelah sekian putaran membuat klip, satu putaran dipakai untuk riset saja; 0 = tidak pernah.
    pub rest_every: u32,
    /// Video klip yang disimpan; yang lebih lama dihapus otomatis. 0 = simpan semua.
    pub keep_clips: u32,
    /// Warna utama tampilan (id dari Theme.qml).
    pub accent: String,
}

impl Default for Settings {
    fn default() -> Self {
        let base = crate::paths::data_dir();
        Settings {
            channels: default_channels(),
            schedule_minutes: 15,
            schedule_enabled: false,
            output_dir: base.join("output"),
            work_dir: base.join("work"),
            media_library_dir: base.join("media"),
            ffmpeg_path: "ffmpeg".into(),
            ffprobe_path: "ffprobe".into(),
            ytdlp_path: "yt-dlp".into(),
            voxcpm_command: String::new(),
            planner_command: String::new(),
            filmcraft_path: "filmcraft-cli".into(),
            renderer: "bawaan".into(),
            etaklip_renderer_command: String::new(),
            ai_planner: true,
            ai_tool: "auto".into(),
            claude_path: "claude".into(),
            codex_path: "codex".into(),
            antigravity_path: "agy".into(),
            skills_dir: base.join("animation-skills"),
            whisper_path: "whisper-cli".into(),
            watermark_text: "OpenKlip".into(),
            outro_text: "Ikuti untuk momen berikutnya".into(),
            outro_brand: "OpenKlip".into(),
            outro_style: crate::outro::RANDOM.into(),
            end_sfx: crate::sfx::RANDOM.into(),
            long_music: String::new(),
            long_every: 0,
            long_minutes: 10,
            watermark_path: String::new(),
            outro_path: String::new(),
            posting_engine: "openklip".into(),
            accounts: BTreeMap::new(),
            openpost_url: "http://localhost:8095".into(),
            openpost_workspace_id: String::new(),
            openpost_accounts: BTreeMap::new(),
            account_mode: "semua".into(),
            automations: vec![],
            automation: String::new(),
            brief: None,
            youtube_privacy: "public".into(),
            youtube_category_id: "20".into(),
            platforms: vec!["youtube".into(), "facebook".into(), "instagram".into()],
            publishing_enabled: true,
            max_attempts_per_run: 12,
            recent_window_hours: 72,
            entries_per_channel: 100,
            duplicate_title_window_hours: 6,
            min_content_seconds: 30.0,
            max_content_seconds: 100.0,
            target_content_seconds: 60.0,
            quota_retry_minutes: 60,
            analytics_min_sample: 5,
            seo_research_enabled: true,
            advice_path: PathBuf::new(),
            tray: true,
            phone: false,
            tray_told: false,
            auto_update: true,
            news: true,
            text_styles: vec![],
            setup_done: false,
            accent: String::new(),
            parallel_runs: 2,
            posts_per_hour: 2,
            posts_per_day: 10,
            best_hours: true,
            rest_every: 2,
            keep_clips: 0,
        }
    }
}

fn ch(id: &str, name: &str, handle: &str, rule: ChannelRule, tags: &[&str]) -> ChannelConfig {
    ChannelConfig {
        id: id.into(),
        name: name.into(),
        url: format!("https://www.youtube.com/@{handle}/streams"),
        rule,
        media_policy: MediaPolicy::LocalOnly,
        enabled: true,
        hashtags: tags.iter().map(|s| s.to_string()).collect(),
        facecam: String::new(),
    }
}

pub fn default_channels() -> Vec<ChannelConfig> {
    use ChannelRule::*;
    vec![
        ChannelConfig {
            facecam: "kanan_bawah".into(),
            ..ch("windah", "Windah Basudara", "windahbasudara", General, &["windahbasudara", "gaming"])
        },
        ch("deankt", "DEANKT", "deanDEANKT", General, &["deankt", "gaming"]),
        ch("ishowspeed", "IShowSpeed", "IShowSpeed", General, &["ishowspeed", "speed"]),
        ch("luthfi", "Luthfi Halimawan", "LuthfiHalimawan", General, &["luthfihalimawan"]),
        ch("ciduk", "Ciduk Warrior", "cidukbeban", CocAttackTutorial, &["clashofclans", "coc", "3bintang"]),
        ch("rinee", "RineeLoyyy", "Rineeeloyyyeh", General, &["rineeloyyy"]),
    ]
}

impl Settings {
    /// Periksa nilai yang diisi pengguna sebelum disimpan.
    pub fn validate(&self) -> anyhow::Result<()> {
        use anyhow::ensure;
        ensure!((5..=1440).contains(&self.schedule_minutes), "jadwal harus 5–1440 menit");
        ensure!((1..=4).contains(&self.parallel_runs), "automation bersamaan harus 1–4");
        ensure!(["semua", "giliran"].contains(&self.account_mode.as_str()), "pembagian akun harus semua atau giliran");
        ensure!((1..=50).contains(&self.max_attempts_per_run), "percobaan per putaran harus 1–50");
        ensure!((1..=100).contains(&self.entries_per_channel), "entri per channel harus 1–100");
        ensure!(
            self.min_content_seconds >= 10.0
                && self.min_content_seconds < self.max_content_seconds
                && self.max_content_seconds <= 180.0
                && (self.min_content_seconds..=self.max_content_seconds).contains(&self.target_content_seconds),
            "durasi klip tidak valid"
        );
        ensure!(["public", "unlisted", "private"].contains(&self.youtube_privacy.as_str()), "privasi YouTube tidak valid");
        ensure!(["openklip", "openpost"].contains(&self.posting_engine.as_str()), "mesin posting tidak dikenal");
        crate::openpost::parse_base(&self.openpost_url)?;
        let mut seen = std::collections::HashSet::new();
        for a in &self.automations {
            ensure!(!a.id.is_empty() && seen.insert(&a.id), "ID automation harus unik");
            ensure!(!a.name.trim().is_empty(), "nama automation masih kosong");
            a.check()?;
        }
        let mut ids = std::collections::HashSet::new();
        for c in &self.channels {
            ensure!(!c.id.is_empty() && ids.insert(&c.id), "ID channel harus unik");
            ensure!(!c.name.trim().is_empty(), "nama channel atau topik masih kosong");
            ensure!(c.is_topic() || c.url.starts_with("https://www.youtube.com/"), "alamat channel {} harus https://www.youtube.com/…", c.name);
        }
        Ok(())
    }

    pub fn own_posting(&self) -> bool {
        self.posting_engine != "openpost"
    }

    /// Akun tujuan klip otomatis menurut mesin posting yang dipakai.
    pub fn targets(&self) -> BTreeMap<String, Vec<String>> {
        let mut m = if self.own_posting() { self.accounts.clone() } else { self.openpost_accounts.iter().map(|(k, v)| (k.clone(), vec![v.clone()])).collect() };
        m.values_mut().for_each(|l| l.retain(|a| !a.is_empty()));
        m.retain(|_, l| !l.is_empty());
        m
    }

    /// Pengaturan khusus satu automation. Automation yang sudah dihapus tidak punya akun tujuan,
    /// supaya klipnya tidak nyasar ke akun lain.
    pub fn for_automation(&self, id: &str) -> Settings {
        let mut s = self.clone();
        if id.is_empty() {
            return s;
        }
        let a = self.automations.iter().find(|a| a.id == id).cloned().unwrap_or_default();
        s.automation = id.into();
        s.channels.iter_mut().for_each(|c| c.enabled = a.channels.contains(&c.id));
        if s.own_posting() {
            s.account_mode = "semua".into();
            s.accounts.clear();
            for acc in a.accounts {
                let p = match acc.split(':').next() { Some("yt") => "youtube", Some("fb") => "facebook", Some("ig") => "instagram", _ => continue };
                s.accounts.entry(p.into()).or_default().push(acc);
            }
        }
        s
    }

    /// Automation berikutnya setelah `last` yang belum berjalan dan lolos `due`. `None` bila tidak ada yang siap.
    pub fn next_automation(&self, last: &str, running: &[String], due: impl Fn(&Automation) -> bool) -> Option<&Automation> {
        let l: Vec<&Automation> = self.automations.iter().filter(|a| a.enabled && !running.contains(&a.id) && a.channels.iter().any(|c| self.channel(c).is_some()) && due(a)).collect();
        // Urutannya mengikuti daftar, walau yang terakhir jalan sudah dimatikan.
        let from = self.automations.iter().position(|a| a.id == last).map_or(0, |i| i + 1);
        l.iter().find(|a| self.automations.iter().position(|x| x.id == a.id) >= Some(from)).or(l.first()).copied()
    }

    pub fn channel(&self, id: &str) -> Option<&ChannelConfig> {
        self.channels.iter().find(|c| c.id == id)
    }
}
