//! Pemeriksaan dan pemasangan alat lewat klik. Unduhan hanya dari sumber resmi dan dimulai oleh pengguna.

use crate::config::Settings;
use crate::{anim, openpost, paths, proc};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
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

/// PATH terbaru. Di Windows dibaca dari registry, karena aplikasi yang dibuka sebelum alat dipasang masih membawa PATH lama.
fn path_dirs() -> Vec<PathBuf> {
    #[allow(unused_mut)]
    let mut out: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}};
        for (root, key) in [(HKEY_CURRENT_USER, "Environment"), (HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment")] {
            if let Ok(p) = RegKey::predef(root).open_subkey(key).and_then(|k| k.get_value::<String, _>("Path")) {
                out.extend(std::env::split_paths(&expand(&p, |n| std::env::var(n).ok())));
            }
        }
    }
    out
}

/// `%NAMA%` di PATH Windows diganti isinya.
#[cfg(any(windows, test))]
fn expand(p: &str, var: impl Fn(&str) -> Option<String>) -> String {
    p.split(';').map(|d| {
        let parts: Vec<&str> = d.split('%').collect();
        parts.iter().enumerate().map(|(i, x)| match i {
            _ if i % 2 == 0 => x.to_string(),
            _ if i + 1 < parts.len() => var(x).unwrap_or_default(),
            _ => format!("%{x}"),
        }).collect::<String>()
    }).collect::<Vec<_>>().join(";")
}

/// Folder tempat orang biasa memasang alat sendiri, di luar PATH.
fn usual_dirs() -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut out = vec![paths::data_dir().join("bin")];
    if !cfg!(windows) {
        out.extend(["/usr/local/bin", "/usr/bin", "/snap/bin", "/opt/ffmpeg/bin", "/opt/ffmpeg", "/home/linuxbrew/.linuxbrew/bin", "/opt/homebrew/bin"].map(PathBuf::from));
        out.extend([".local/bin", "bin"].map(|d| home.join(d)));
        return out;
    }
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
    let local = dirs::data_local_dir().unwrap_or_default();
    let packages = local.join("Microsoft/WinGet/Packages");
    out.push(local.join("Microsoft/WinGet/Links"));
    out.push(home.join("scoop/shims"));
    out.push(var("ChocolateyInstall").unwrap_or_else(|| r"C:\ProgramData\chocolatey".into()).join("bin"));
    let mut roots = vec![packages, home, local.join("Programs"), r"C:\".into(), r"D:\".into(), r"C:\Tools".into()];
    roots.extend(["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|n| var(n)));
    for r in roots {
        out.extend(unpacked(&r));
    }
    out
}

/// Folder `ffmpeg…` di dalam `root` beserta `bin`-nya. Zip FFmpeg sering terekstrak dua lapis.
fn unpacked(root: &Path) -> Vec<PathBuf> {
    let named = |d: &Path| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("ffmpeg")) && p.is_dir()).collect();
        v.sort();
        v.reverse();
        v
    };
    named(root).into_iter().flat_map(|d| std::iter::once(d.clone()).chain(named(&d))).flat_map(|d| [d.join("bin"), d]).collect()
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// Cari program yang benar-benar bisa dijalankan: dari pengaturan dulu, lalu PATH, lalu folder yang lazim.
async fn seek(set: &str, name: &str, arg: &str, dirs: &[PathBuf]) -> Option<String> {
    let set = set.trim().trim_matches('"');
    if !set.is_empty() && version(set, arg).await.is_some() {
        return Some(set.into());
    }
    let p = Path::new(set);
    let mut near = vec![];
    if p.is_dir() {
        near = vec![p.join("bin"), p.to_path_buf()];
        near.extend(unpacked(p));
    }
    for f in near.iter().chain(dirs).map(|d| d.join(exe(name))).filter(|f| f.is_file()) {
        let f = f.to_string_lossy().into_owned();
        if version(&f, arg).await.is_some() {
            return Some(f);
        }
    }
    None
}

/// Pakai alat yang sudah ada di komputer. Benar bila ada lokasi yang berubah.
pub async fn detect(s: &mut Settings) -> bool {
    let before = (s.ffmpeg_path.clone(), s.ffprobe_path.clone(), s.ytdlp_path.clone(), s.whisper_path.clone());
    let mut dirs = path_dirs();
    dirs.extend(usual_dirs());
    if let Some(f) = seek(&s.ffmpeg_path, "ffmpeg", "-version", &dirs).await {
        s.ffmpeg_path = f;
    }
    // ffprobe biasanya di sebelah ffmpeg.
    if let Some(d) = Path::new(&s.ffmpeg_path).parent().filter(|d| !d.as_os_str().is_empty()) {
        dirs.insert(0, d.to_path_buf());
    }
    if let Some(f) = seek(&s.ffprobe_path, "ffprobe", "-version", &dirs).await {
        s.ffprobe_path = f;
    }
    if let Some(f) = seek(&s.ytdlp_path, "yt-dlp", "--version", &dirs).await {
        s.ytdlp_path = f;
    }
    if let Some(f) = seek(&s.whisper_path, "whisper-cli", "--help", &dirs).await {
        s.whisper_path = f;
    }
    before != (s.ffmpeg_path.clone(), s.ffprobe_path.clone(), s.ytdlp_path.clone(), s.whisper_path.clone())
}

/// Pakai alat dari lokasi yang ditunjuk pengguna: berkas programnya atau foldernya.
pub async fn locate(s: &mut Settings, id: &str, path: &Path) -> Result<()> {
    let dir = if path.is_dir() { path } else { path.parent().context("lokasi tidak dikenal")? };
    let dir = dir.to_string_lossy();
    match id {
        "ffmpeg" => {
            s.ffmpeg_path = seek(&dir, "ffmpeg", "-version", &[]).await.context("FFmpeg yang bisa dijalankan tidak ada di situ")?;
            let near = Path::new(&s.ffmpeg_path).parent().unwrap_or(Path::new("")).to_path_buf();
            s.ffprobe_path = seek("", "ffprobe", "-version", &[near]).await.context("ffprobe tidak ada di sebelah FFmpeg. Unduh paket FFmpeg yang lengkap")?;
        }
        "ytdlp" => s.ytdlp_path = seek(&dir, "yt-dlp", "--version", &[]).await.context("yt-dlp yang bisa dijalankan tidak ada di situ")?,
        _ => bail!("lokasi alat ini tidak bisa dipilih"),
    }
    Ok(())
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
    let half = ff.is_some() && fp.is_none();
    let mut out = vec![
        t("ffmpeg", "FFmpeg", "Memotong dan memeriksa video", true, ff.filter(|_| fp.is_some()), win, "https://ffmpeg.org/download.html"),
        t("ytdlp", "yt-dlp", "Membaca daftar live, transkrip, dan riset kata kunci", true, yt, true, "https://github.com/yt-dlp/yt-dlp"),
        t("filmcraft", "FilmCraft", "Opsional. Editor bawaan sudah cukup tanpa ini", false, fc, false, ""),
        t("docker", "Docker", "Menjalankan OpenPost gratis di komputer ini", false, dk, win, "https://www.docker.com/products/docker-desktop/"),
        t("whisper", "Teks otomatis", "Mengubah ucapan jadi subtitle di komputer ini (unduhan 148 MB)", false,
            speech.clone().filter(|_| model), speech.is_some() || win, "https://github.com/ggml-org/whisper.cpp"),
        t("modnet", "Pemotong orang", "Menghapus latar untuk thumbnail dan foto, di komputer ini (unduhan 26 MB)", false,
            crate::thumbnail::model().exists().then(|| "Siap".into()), true, "https://github.com/ZHKKKe/MODNet"),
        t("ai", "ChatGPT desktop, Codex, Claude Code, atau Antigravity CLI", "Menulis naskah animasi. Memakai kuota akunmu sendiri", false, ai.map(|a| anim::ai_name(a.0).to_string()), false, "https://claude.com/claude-code"),
        t("skills", "Gaya animasi", "Mesin gambar untuk mode Animasi", false, skills, missing.is_empty(), anim::SKILLS_REPO),
    ];
    if half && let Some(x) = out.iter_mut().find(|x| x.id == "ffmpeg") {
        x.detail = "FFmpeg ada, tapi ffprobe tidak ketemu. Keduanya ada di paket FFmpeg yang lengkap".into();
    }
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

/// Unduh satu berkas model dan pakai hanya kalau isinya persis seperti yang diharapkan.
pub(crate) async fn install_model(url: &str, sha: &str, out: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(out.parent().context("folder model")?)?;
    let data = client()?.get(url).send().await?.error_for_status()?.bytes().await?;
    if hex(&Sha256::digest(&data)) != sha {
        bail!("checksum model tidak cocok, unduhan dibuang");
    }
    let tmp = out.with_extension("tmp");
    std::fs::write(&tmp, &data)?;
    std::fs::rename(tmp, out)?;
    Ok(())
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
        install_model(crate::fx::WHISPER_URL, crate::fx::WHISPER_SHA, &out).await?;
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
            // Winget melapor gagal kalau FFmpeg sudah terpasang, jadi yang menentukan adalah FFmpeg-nya ketemu atau tidak.
            let r = winget("Gyan.FFmpeg").await;
            detect(s).await;
            if version(&s.ffmpeg_path, "-version").await.is_none() || version(&s.ffprobe_path, "-version").await.is_none() {
                r?;
                bail!("FFmpeg terpasang, tapi belum ketemu. Tekan Pilih lokasi");
            }
        }
        "whisper" => install_whisper(s).await?,
        "docker" => winget("Docker.DockerDesktop").await?,
        "modnet" => {
            crate::thumbnail::ready().await?;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_windows_variables() {
        let v = |n: &str| (n == "SystemRoot").then(|| r"C:\Windows".to_string());
        assert_eq!(expand(r"%SystemRoot%\system32;C:\100%;%TIDAK%\x", v), r"C:\Windows\system32;C:\100%;\x");
    }

    /// FFmpeg yang diekstrak sendiri, dua lapis dan di luar PATH, harus tetap ketemu.
    #[tokio::test]
    async fn finds_ffmpeg_unpacked_by_hand() {
        // Milik Chocolatey di PATH cuma perantara yang tidak bisa disalin; berkas aslinya ada di `lib`.
        let real = |n: &str| std::iter::once(PathBuf::from(r"C:\ProgramData\chocolatey\lib\ffmpeg\tools\ffmpeg\bin")).chain(path_dirs()).map(|d| d.join(exe(n))).find(|f| f.is_file()).unwrap();
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("FFmpeg-8/ffmpeg-8-full_build/bin");
        std::fs::create_dir_all(&bin).unwrap();
        for n in ["ffmpeg", "ffprobe"] {
            #[cfg(unix)]
            std::os::unix::fs::symlink(real(n), bin.join(n)).unwrap();
            #[cfg(windows)]
            std::fs::copy(real(n), bin.join(exe(n))).unwrap();
        }
        assert!(unpacked(t.path()).contains(&bin));
        let mut s = Settings { ffmpeg_path: "tidak-ada".into(), ..Default::default() };
        locate(&mut s, "ffmpeg", t.path()).await.unwrap();
        assert_eq!(Path::new(&s.ffmpeg_path), bin.join(exe("ffmpeg")));
        assert_eq!(Path::new(&s.ffprobe_path), bin.join(exe("ffprobe")));
        let empty = tempfile::tempdir().unwrap();
        assert!(locate(&mut s, "ffmpeg", empty.path()).await.is_err());
        // Lokasi lama yang sudah hilang diganti dengan yang ada di PATH.
        s.ffmpeg_path = empty.path().join("ffmpeg").to_string_lossy().into_owned();
        assert!(detect(&mut s).await && version(&s.ffmpeg_path, "-version").await.is_some());
    }
}
