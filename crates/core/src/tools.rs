//! Pemeriksaan dan pemasangan alat lewat klik. Unduhan hanya dari sumber resmi dan dimulai oleh pengguna.

use crate::config::Settings;
use crate::{anim, openpost, paths, proc};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub why: &'static str,
    pub required: bool,
    pub ok: bool,
    pub detail: String,
    /// Tombol "Pasang" tersedia.
    pub can_install: bool,
    /// Halaman resmi bila harus dipasang sendiri.
    pub link: &'static str,
}

async fn version(program: &str, arg: &str) -> Option<String> {
    let mut c = proc::cmd(program);
    c.arg(arg);
    let o = proc::run(c, Duration::from_secs(20), program).await.ok()?;
    let t = if o.stdout.is_empty() { o.stderr } else { o.stdout };
    Some(String::from_utf8_lossy(&t).lines().next().unwrap_or("").chars().take(60).collect())
}

pub async fn check(s: &Settings) -> Vec<Tool> {
    let win = cfg!(windows);
    let py = if win { "python" } else { "python3" };
    let (ff, fp, yt, fc, dk, node, pyv, git, ai) = tokio::join!(
        version(&s.ffmpeg_path, "-version"),
        version(&s.ffprobe_path, "-version"),
        version(&s.ytdlp_path, "--version"),
        version(&s.filmcraft_path, "--version"),
        version("docker", "--version"),
        version("node", "--version"),
        version(py, "--version"),
        version("git", "--version"),
        anim::find_ai(s),
    );
    let t = |id, name, why, required, v: Option<String>, can_install, link| Tool {
        id, name, why, required, ok: v.is_some(), detail: v.unwrap_or_else(|| "Belum terpasang".into()), can_install, link,
    };
    let missing: Vec<&str> =
        [("Node.js", node.is_some()), ("Python", pyv.is_some()), ("Git", git.is_some())].into_iter().filter(|x| !x.1).map(|x| x.0).collect();
    let model = crate::fx::whisper_model().exists();
    let speech = whisper_engine(s).await;
    let skills = anim::skills_ready(&s.skills_dir).then(|| format!("{} gaya siap", anim::STYLES.len()));
    let mut out = vec![
        t("ffmpeg", "FFmpeg", "Memotong dan memeriksa video", true, ff.filter(|_| fp.is_some()), win, "https://ffmpeg.org/download.html"),
        t("ytdlp", "yt-dlp", "Membaca daftar live, transkrip, dan riset kata kunci", true, yt, true, "https://github.com/yt-dlp/yt-dlp"),
        t("filmcraft", "FilmCraft", "Opsional. Editor bawaan sudah cukup tanpa ini", false, fc, false, ""),
        t("docker", "Docker", "Menjalankan OpenPost gratis di komputer ini", false, dk, win, "https://www.docker.com/products/docker-desktop/"),
        t("whisper", "Teks otomatis", "Mengubah ucapan jadi subtitle di komputer ini (unduhan 148 MB)", false,
            speech.clone().filter(|_| model), speech.is_some() || win, "https://github.com/ggml-org/whisper.cpp"),
        t("ai", "Claude Code atau Codex", "Menulis naskah animasi. Memakai kuota akunmu sendiri", false, ai.map(|a| a.0.to_string()), false, "https://claude.com/claude-code"),
        t("skills", "Gaya animasi", "Mesin gambar untuk mode Animasi", false, skills, missing.is_empty(), anim::SKILLS_REPO),
    ];
    if let Some(x) = out.iter_mut().find(|x| x.id == "skills" && !x.ok && !missing.is_empty()) {
        x.detail = format!("Pasang dulu {}", missing.join(", "));
    }
    out
}

/// Mesin teks otomatis: `whisper-cli`, atau filter whisper di FFmpeg.
async fn whisper_engine(s: &Settings) -> Option<String> {
    if version(&s.whisper_path, "--help").await.is_some() {
        return Some("whisper.cpp".into());
    }
    let mut c = proc::cmd(&s.ffmpeg_path);
    c.args(["-hide_banner", "-filters"]);
    let o = proc::run(c, Duration::from_secs(20), "ffmpeg").await.ok()?;
    String::from_utf8_lossy(&o.stdout).lines().any(|l| l.split_whitespace().nth(1) == Some("whisper")).then(|| "FFmpeg whisper".into())
}

async fn install_whisper(s: &mut Settings) -> Result<()> {
    let c = client()?;
    if whisper_engine(s).await.is_none() {
        if !cfg!(windows) {
            bail!("pasang whisper.cpp dari pengelola paket sistemmu dulu");
        }
        let r: serde_json::Value = c.get("https://api.github.com/repos/ggml-org/whisper.cpp/releases/latest").send().await?.error_for_status()?.json().await?;
        let a = r["assets"].as_array().into_iter().flatten().find(|a| a["name"] == "whisper-bin-x64.zip").context("rilis whisper.cpp tidak ditemukan")?;
        let want = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).context("rilis whisper.cpp tanpa checksum")?;
        let data = c.get(a["browser_download_url"].as_str().unwrap_or("")).send().await?.error_for_status()?.bytes().await?;
        if hex(&Sha256::digest(&data)) != want {
            bail!("checksum whisper.cpp tidak cocok, unduhan dibuang");
        }
        let dir = paths::data_dir().join("bin").join("whisper");
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("w.zip"), &data)?;
        let mut t = proc::cmd("tar");
        t.current_dir(&dir).args(["-xf", "w.zip"]);
        proc::run(t, Duration::from_secs(120), "ekstrak whisper.cpp").await?;
        let exe = [dir.join("Release/whisper-cli.exe"), dir.join("whisper-cli.exe")].into_iter().find(|p| p.exists()).context("whisper-cli tidak ada di dalam rilis")?;
        s.whisper_path = exe.to_string_lossy().into_owned();
    }
    let out = crate::fx::whisper_model();
    if !out.exists() {
        std::fs::create_dir_all(out.parent().unwrap())?;
        let data = c.get(crate::fx::WHISPER_URL).send().await?.error_for_status()?.bytes().await?;
        if hex(&Sha256::digest(&data)) != crate::fx::WHISPER_SHA {
            bail!("checksum model tidak cocok, unduhan dibuang");
        }
        let tmp = out.with_extension("tmp");
        std::fs::write(&tmp, &data)?;
        std::fs::rename(tmp, &out)?;
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent("OpenKlip").timeout(Duration::from_secs(600)).build()?)
}

/// Unduh yt-dlp dari rilis GitHub resmi dan cocokkan SHA-256 sebelum dipakai.
async fn install_ytdlp() -> Result<PathBuf> {
    let name = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", _) => "yt-dlp.exe",
        ("macos", _) => "yt-dlp_macos",
        (_, "aarch64") => "yt-dlp_linux_aarch64",
        _ => "yt-dlp_linux",
    };
    let base = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
    let c = client()?;
    let sums = c.get(format!("{base}/SHA2-256SUMS")).send().await?.error_for_status()?.text().await?;
    let want = sums
        .lines()
        .find_map(|l| l.split_once("  ").filter(|x| x.1.trim() == name).map(|x| x.0.to_lowercase()))
        .context("checksum yt-dlp tidak ditemukan")?;
    let data = c.get(format!("{base}/{name}")).send().await?.error_for_status()?.bytes().await?;
    let got = hex(&Sha256::digest(&data));
    if got != want {
        bail!("checksum yt-dlp tidak cocok, unduhan dibuang");
    }
    let dir = paths::data_dir().join("bin");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
    let tmp = dir.join("yt-dlp.tmp");
    std::fs::write(&tmp, &data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

async fn winget(id: &str) -> Result<()> {
    if !cfg!(windows) {
        bail!("pasang lewat pengelola paket sistemmu");
    }
    let mut c = proc::cmd("winget");
    c.args(["install", "--exact", "--id", id, "--accept-source-agreements", "--accept-package-agreements", "--disable-interactivity"]);
    proc::run(c, Duration::from_secs(1800), "winget").await?;
    Ok(())
}

/// Pasang satu alat. Pengaturan yang perlu berubah dikembalikan lewat `s`.
pub async fn install(s: &mut Settings, id: &str) -> Result<()> {
    match id {
        "ytdlp" => s.ytdlp_path = install_ytdlp().await?.to_string_lossy().into_owned(),
        "ffmpeg" => {
            winget("Gyan.FFmpeg").await?;
            // PATH proses ini belum berubah setelah pemasangan, jadi pakai pintasan winget langsung.
            if let Some(links) = dirs::data_local_dir().map(|d| d.join("Microsoft/WinGet/Links")).filter(|d| d.join("ffmpeg.exe").exists()) {
                s.ffmpeg_path = links.join("ffmpeg.exe").to_string_lossy().into_owned();
                s.ffprobe_path = links.join("ffprobe.exe").to_string_lossy().into_owned();
            }
        }
        "whisper" => install_whisper(s).await?,
        "docker" => winget("Docker.DockerDesktop").await?,
        "skills" => anim::install_skills(&s.skills_dir).await?,
        _ => bail!("alat ini harus dipasang sendiri"),
    }
    Ok(())
}

pub const LOCAL_OPENPOST: &str = "http://localhost:8095";

const COMPOSE: &str = r#"# Dibuat oleh OpenKlip. OpenPost hanya bisa dibuka dari komputer ini.
name: openklip-openpost
services:
  openpost:
    image: ghcr.io/getopenpost/openpost:latest
    restart: unless-stopped
    stop_grace_period: 30s
    ports:
      - "127.0.0.1:8095:8080"
    volumes:
      - openpost_data:/data
    environment:
      - OPENPOST_PORT=8080
      - OPENPOST_MEDIA_PATH=/data/media
      - OPENPOST_APP_URL=http://localhost:8095
volumes:
  openpost_data:
"#;

/// Jalankan OpenPost gratis di komputer ini lewat Docker, lalu tunggu sampai siap.
pub async fn start_local_openpost() -> Result<()> {
    let dir = paths::data_dir().join("openpost");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("compose.yaml"), COMPOSE)?;
    let mut c = proc::cmd("docker");
    c.current_dir(&dir).args(["compose", "up", "-d"]);
    proc::run(c, Duration::from_secs(1800), "Docker").await.map_err(|e| {
        let t = format!("{e:#}");
        if t.contains("permission denied") {
            anyhow::anyhow!("akunmu belum boleh memakai Docker. Tambahkan ke grup docker lalu masuk ulang ke komputer.")
        } else if t.contains("daemon") || t.contains("pipe") {
            anyhow::anyhow!("Docker belum berjalan. Buka Docker Desktop, tunggu sampai siap, lalu klik lagi.")
        } else {
            e
        }
    })?;
    let api = openpost::OpenPost::new(LOCAL_OPENPOST, None)?;
    for _ in 0..90 {
        if api.health().await.is_ok() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    bail!("OpenPost belum siap setelah tiga menit. Coba klik lagi sebentar lagi.")
}
