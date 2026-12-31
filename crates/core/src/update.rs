//! Pembaruan otomatis dari GitHub Releases: unduh, cocokkan SHA-256, tutup aplikasi, pasang, lalu buka versi barunya.

use crate::{paths, proc};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PAGE: &str = "https://github.com/Araryarch67/OpenKlip/releases/latest";
const API: &str = "https://api.github.com/repos/Araryarch67/OpenKlip/releases/latest";
/// Dipakai versi baru yang dibuka pembaruan: tunggu yang lama benar-benar berhenti.
pub const AFTER: &str = "--baru";
/// Tetap di area ikon, karena jendelanya memang sedang disembunyikan.
pub const HIDDEN: &str = "--tersembunyi";

/// Cara OpenKlip terpasang di komputer ini menentukan cara menggantinya.
#[derive(Debug, Clone, PartialEq)]
pub enum Install {
    /// Dipasang lewat OpenKlip-Setup.exe.
    Setup,
    AppImage(PathBuf),
    /// Paket deb; butuh sandi administrator, jadi hanya saat pengguna menekan tombolnya.
    Deb,
    /// Portable, hasil kompilasi sendiri, atau folder yang tidak bisa ditulis.
    Manual,
}

impl Install {
    fn asset(&self) -> Option<&'static str> {
        match self {
            Install::Setup => Some("OpenKlip-Setup.exe"),
            Install::AppImage(_) => Some("OpenKlip-x86_64.AppImage"),
            Install::Deb => Some("OpenKlip-amd64.deb"),
            Install::Manual => None,
        }
    }

    pub fn silent(&self) -> bool {
        matches!(self, Install::Setup | Install::AppImage(_))
    }
}

pub fn install() -> Install {
    if let Some(p) = crate::remote::appimage() {
        // Menulis di foldernya dicoba sungguhan; izin berkas saja tidak menceritakan semuanya.
        let probe = p.with_extension("openklip-cek");
        let ok = std::fs::write(&probe, b"").is_ok();
        let _ = std::fs::remove_file(&probe);
        return if ok { Install::AppImage(p) } else { Install::Manual };
    }
    let exe = std::env::current_exe().unwrap_or_default();
    if cfg!(windows) && exe.parent().is_some_and(|d| d.join("unins000.exe").is_file()) {
        return Install::Setup;
    }
    if exe.canonicalize().is_ok_and(|p| p.starts_with("/opt/openklip")) { Install::Deb } else { Install::Manual }
}

fn number(v: &str) -> Option<(u32, u32, u32)> {
    let mut p = v.trim().trim_start_matches('v').split('.').map(|x| x.parse().ok());
    let r = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(r)
}

pub fn newer(v: &str, now: &str) -> bool {
    matches!((number(v), number(now)), (Some(a), Some(b)) if a > b)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub notes: String,
    url: String,
    sha: String,
}

fn read(v: &Value, asset: Option<&str>) -> Result<Release> {
    let version = v["tag_name"].as_str().context("rilis tanpa nomor versi")?.trim_start_matches('v').to_string();
    let (mut url, mut sha) = (String::new(), String::new());
    if let Some(name) = asset {
        let a = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name).with_context(|| format!("berkas {name} tidak ada di rilis {version}"))?;
        url = a["browser_download_url"].as_str().context("alamat unduhan tidak ada")?.into();
        sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64).context("rilis ini tanpa checksum, jadi tidak dipasang")?.to_lowercase();
    }
    Ok(Release { version, notes: v["body"].as_str().unwrap_or("").chars().take(1500).collect(), url, sha })
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent("OpenKlip").connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(60)).build()?)
}

/// Alamat rilis bisa diganti hanya di versi uji coba.
fn api() -> String {
    std::env::var("OPENKLIP_UJI_RILIS").ok().filter(|_| cfg!(debug_assertions)).unwrap_or_else(|| API.into())
}

/// Versi yang lebih baru dari yang sedang berjalan.
pub async fn check(i: &Install) -> Result<Option<Release>> {
    let v: Value = client()?.get(api()).send().await?.error_for_status()?.json().await?;
    let tag = v["tag_name"].as_str().unwrap_or("");
    if !newer(tag, env!("CARGO_PKG_VERSION")) { Ok(None) } else { read(&v, i.asset()).map(Some) }
}

fn dir() -> PathBuf {
    paths::data_dir().join("pembaruan")
}

fn hash(p: &Path) -> Result<String> {
    let mut h = Sha256::new();
    std::io::copy(&mut std::fs::File::open(p)?, &mut h)?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Unduh ke folder data dan cocokkan checksum-nya. Yang sudah lengkap tidak diunduh lagi.
pub async fn download(r: &Release, progress: impl Fn(u8)) -> Result<PathBuf> {
    let name = r.url.rsplit('/').next().filter(|n| n.starts_with("OpenKlip-")).context("nama berkas rilis tidak dikenal")?;
    let out = dir().join(format!("{}-{name}", r.version));
    if out.is_file() && hash(&out)? == r.sha {
        return Ok(out);
    }
    // Sisa unduhan versi sebelumnya; folder ini hanya dipakai pembaruan.
    let _ = std::fs::remove_dir_all(dir());
    std::fs::create_dir_all(dir())?;
    let part = out.with_extension("sebagian");
    let mut res = client()?.get(&r.url).send().await?.error_for_status()?;
    let total = res.content_length().unwrap_or(0).max(1);
    let (mut f, mut n) = (std::fs::File::create(&part)?, 0u64);
    while let Some(c) = res.chunk().await? {
        f.write_all(&c)?;
        n += c.len() as u64;
        progress((n * 100 / total).min(100) as u8);
    }
    f.sync_all()?;
    drop(f);
    if hash(&part)? != r.sha {
        let _ = std::fs::remove_file(&part);
        bail!("checksum tidak cocok, unduhan dibuang");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&part, &out)?;
    if name.ends_with(".AppImage") {
        // Yang tidak bisa dijalankan di komputer ini tidak boleh menggantikan yang masih jalan.
        crate::agents::probe(&out.to_string_lossy()).await.context("versi baru tidak bisa dijalankan di komputer ini")?;
    }
    Ok(out)
}

/// Pembaruan yang sudah diunduh dan menunggu dipasang.
#[derive(Debug, Serialize, Deserialize)]
struct Pending {
    release: Release,
    file: PathBuf,
    /// Boleh dipasang sendiri saat OpenKlip dibuka lagi.
    auto: bool,
    tried: bool,
}

fn pending_file() -> PathBuf {
    dir().join("siap.json")
}

fn keep(p: &Pending) -> Result<()> {
    Ok(std::fs::write(pending_file(), serde_json::to_vec(p)?)?)
}

/// `false` bila versi ini pernah dicoba dan gagal; pengguna harus menekan tombolnya sendiri.
pub fn remember(r: &Release, file: &Path, auto: bool) -> Result<bool> {
    let tried = pending().is_some_and(|p| p.release.version == r.version && p.tried);
    keep(&Pending { release: r.clone(), file: file.into(), auto, tried })?;
    Ok(!tried)
}

fn pending() -> Option<Pending> {
    serde_json::from_slice(&std::fs::read(pending_file()).ok()?).ok()
}

/// Pasang yang sudah diunduh sebelum mesin menyala. `true` berarti versi baru sedang dibuka dan yang ini harus berhenti.
pub fn on_start() -> bool {
    let Some(p) = pending() else { return false };
    if !newer(&p.release.version, env!("CARGO_PKG_VERSION")) {
        // Sudah terpasang.
        let _ = std::fs::remove_dir_all(dir());
        return false;
    }
    let i = install();
    // Yang pernah gagal tidak dicoba lagi sendiri, supaya OpenKlip tetap bisa dibuka.
    if !p.auto || p.tried || !i.silent() {
        return false;
    }
    match apply(&i, &p.release, &p.file, false) {
        Ok(()) => true,
        Err(x) => {
            tracing::warn!("pembaruan: {x:#}");
            false
        }
    }
}

fn detach(c: &mut std::process::Command) -> Result<()> {
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(c, 0);
    c.spawn()?;
    Ok(())
}

/// Ganti programnya dan buka versi barunya. Versi baru menunggu sampai proses ini berhenti, jadi pemanggil wajib segera menutup aplikasi.
pub fn apply(i: &Install, r: &Release, file: &Path, hidden: bool) -> Result<()> {
    ensure!(hash(file)? == r.sha, "berkas pembaruan berubah setelah diunduh, jadi tidak dipasang");
    if let Some(p) = pending() {
        keep(&Pending { tried: true, ..p })?;
    }
    let args: &[&str] = if hidden { &[AFTER, HIDDEN] } else { &[AFTER] };
    match i {
        Install::Setup => {
            // Installer menutup sisa OpenKlip yang masih terbuka, memasang, lalu membukanya lagi.
            let mut c = std::process::Command::new(file);
            c.args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/buka=1"]);
            if hidden {
                c.arg("/diam=1");
            }
            detach(&mut c)
        }
        Install::AppImage(at) => {
            let new = at.with_extension("openklip-baru");
            std::fs::copy(file, &new)?;
            std::fs::rename(&new, at)?;
            let mut c = std::process::Command::new(at);
            crate::link::clean(&mut c);
            detach(c.args(args))
        }
        Install::Deb => {
            let out = proc::cmd("pkexec").into_std().args(["dpkg", "-i"]).arg(file).output().context("pkexec tidak ada. Pasang berkas .deb-nya sendiri")?;
            ensure!(out.status.success(), "pemasangan dibatalkan atau gagal");
            let mut c = std::process::Command::new("/usr/bin/openklip");
            detach(c.args(args))
        }
        Install::Manual => bail!("versi ini harus diperbarui sendiri lewat halaman rilis"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(newer("v0.1.10", "0.1.9"));
        for v in ["v0.1.4", "0.1.3", "v0.2", "nightly", "v1.0.0-rc1"] {
            assert!(!newer(v, "0.1.4"), "{v}");
        }
    }

    #[test]
    fn a_release_without_checksum_is_refused() {
        let v = |d: Value| json!({"tag_name":"v9.0.0","body":"x","assets":[{"name":"OpenKlip-Setup.exe","browser_download_url":"https://x/OpenKlip-Setup.exe","digest":d}]});
        let r = read(&v(json!(format!("sha256:{}", "a".repeat(64)))), Some("OpenKlip-Setup.exe")).unwrap();
        assert_eq!((r.version.as_str(), r.sha.len()), ("9.0.0", 64));
        assert!(read(&v(Value::Null), Some("OpenKlip-Setup.exe")).is_err());
        assert!(read(&v(json!("sha256:a")), Some("OpenKlip-amd64.deb")).is_err());
    }
}
