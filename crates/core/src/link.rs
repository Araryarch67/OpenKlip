//! Membuka alamat web atau folder di aplikasi bawaan komputer, dan memastikan pembukanya memang jalan.
//! `Qt.openUrlExternally` di Wayland menunggu izin fokus dari desktop dan tetap menjawab berhasil walau browsernya tidak pernah dipanggil.

use anyhow::{Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Percakapan baru di ChatGPT desktop; hanya mengisi kotak ketik, pengguna sendiri yang mengirim.
const CHAT: &str = "codex://new?prompt=";

/// Hanya alamat web, percakapan ChatGPT, dan folder yang ada; berkas lain tidak dibuka supaya tidak ada program yang ikut dijalankan.
fn allowed(target: &str) -> bool {
    let web = target.strip_prefix(CHAT).or_else(|| target.strip_prefix("https://")).or_else(|| target.strip_prefix("http://"));
    web.is_some_and(|x| !x.is_empty() && !x.starts_with('/')) && !target.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"') || Path::new(target).is_dir()
}

fn openers(target: &str) -> Vec<Vec<String>> {
    let l: Vec<Vec<&str>> = if cfg!(windows) {
        if target.contains("://") { vec![vec!["rundll32", "url.dll,FileProtocolHandler"], vec!["explorer"]] } else { vec![vec!["explorer"]] }
    } else {
        let mut l = vec![vec!["xdg-open"], vec!["gio", "open"]];
        if target.starts_with("http") {
            l.extend(["x-www-browser", "firefox", "google-chrome-stable", "google-chrome", "chromium", "brave", "microsoft-edge-stable"].map(|x| vec![x]));
        }
        l
    };
    l.into_iter().map(|c| c.into_iter().map(String::from).chain([target.to_string()]).collect()).collect()
}

/// Browser tidak boleh ikut memakai pustaka yang dibawa AppImage; banyak yang gagal terbuka karenanya.
pub(crate) fn clean(c: &mut Command) {
    let Some(dir) = std::env::var("APPDIR").ok().filter(|d| !d.is_empty()) else { return };
    for (k, v) in std::env::vars() {
        if ["LD_LIBRARY_PATH", "LD_PRELOAD", "QT_PLUGIN_PATH", "QT_QPA_PLATFORM_PLUGIN_PATH", "QML_IMPORT_PATH", "QML2_IMPORT_PATH"].contains(&k.as_str()) {
            c.env_remove(k);
        } else if ["PATH", "XDG_DATA_DIRS"].contains(&k.as_str()) {
            c.env(k, v.split(':').filter(|p| !p.starts_with(&dir)).collect::<Vec<_>>().join(":"));
        }
    }
}

/// Coba satu per satu. Yang langsung keluar dengan galat dianggap gagal; yang masih jalan berarti sudah menjadi browsernya.
fn first(list: &[Vec<String>], wait: Duration) -> bool {
    list.iter().any(|l| {
        let mut c = Command::new(&l[0]);
        c.args(&l[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        clean(&mut c);
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        let Ok(mut child) = c.spawn() else { return false };
        let t = Instant::now();
        while t.elapsed() < wait {
            match child.try_wait() {
                // `explorer` selalu keluar dengan kode 1 walau berhasil.
                Ok(Some(s)) => return s.success() || l[0] == "explorer",
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => return false,
            }
        }
        std::thread::spawn(move || child.wait());
        true
    })
}

pub fn open(target: &str) -> Result<()> {
    if !allowed(target) {
        bail!("alamat ini tidak bisa dibuka");
    }
    // Folder boleh ditulis relatif terhadap tempat OpenKlip bekerja.
    let full = if target.contains("://") { target.to_string() } else { std::path::absolute(target)?.to_string_lossy().into_owned() };
    if !first(&openers(&full), Duration::from_secs(4)) {
        bail!("{}", if target.starts_with(CHAT) { "ChatGPT tidak bisa dibuka otomatis. Buka sendiri aplikasinya, lalu minta sesuatu ke OpenKlip" } else { "Browser tidak bisa dibuka otomatis" });
    }
    Ok(())
}

/// Minta desktop membuka pemilih berkasnya (portal: gaya Dolphin di KDE, Files di GNOME) dan tunggu jawabannya.
/// Daftar kosong berarti dibatalkan; galat berarti desktop ini tidak punya pemilih berkas.
#[cfg(target_os = "linux")]
pub fn pick(title: &str, name: &str, globs: &[String], many: bool) -> Result<Vec<String>> {
    use dbus::arg::{PropMap, RefArg, Variant};
    use std::sync::mpsc;
    let c = dbus::blocking::Connection::new_session()?;
    let token = format!("openklip{}", uuid::Uuid::new_v4().simple());
    let me = c.unique_name().trim_start_matches(':').replace('.', "_");
    let path = format!("/org/freedesktop/portal/desktop/request/{me}/{token}");
    let (tx, rx) = mpsc::channel();
    // Jawabannya didengarkan sebelum permintaan dikirim, supaya tidak terlewat.
    let rule = dbus::message::MatchRule::new_signal("org.freedesktop.portal.Request", "Response").with_path(path);
    c.add_match(rule, move |(code, r): (u32, PropMap), _, _| {
        let l: Vec<String> = r.get("uris").and_then(|v| v.0.as_iter()).into_iter().flatten().flat_map(|x| match x.as_str() {
            Some(s) => vec![s.to_string()],
            None => x.as_iter().into_iter().flatten().filter_map(|y| y.as_str().map(String::from)).collect(),
        }).collect();
        let _ = tx.send((code, l));
        true
    })?;
    let mut o = PropMap::new();
    o.insert("handle_token".into(), Variant(Box::new(token)));
    o.insert("multiple".into(), Variant(Box::new(many)));
    if !globs.is_empty() {
        // Portal membedakan huruf besar, sedangkan kamera sering menulis .MP4.
        let l: Vec<(u32, String)> = globs.iter().flat_map(|g| [g.clone(), g.to_uppercase()]).map(|g| (0, g)).collect();
        o.insert("filters".into(), Variant(Box::new(vec![(name.to_string(), l)])));
    }
    let p = c.with_proxy("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", Duration::from_secs(10));
    let _: (dbus::Path,) = p.method_call("org.freedesktop.portal.FileChooser", "OpenFile", ("", title, o))?;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(1800) {
        c.process(Duration::from_millis(500))?;
        if let Ok((code, l)) = rx.try_recv() {
            // 0 = dipilih, 1 = dibatalkan orangnya, 2 = desktopnya gagal.
            if code >= 2 {
                bail!("desktop gagal membuka pemilih berkas");
            }
            return Ok(l);
        }
    }
    Ok(vec![])
}

#[cfg(not(target_os = "linux"))]
pub fn pick(_: &str, _: &str, _: &[String], _: bool) -> Result<Vec<String>> {
    bail!("memakai pemilih berkas bawaan sistem")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_and_folders() {
        for x in ["https://console.cloud.google.com/auth/overview/personal", "http://localhost:3000/a?b=c&d=e", "codex://new?prompt=Halo%20OpenKlip"] {
            assert!(allowed(x), "{x}");
        }
        assert!(allowed(&std::env::temp_dir().to_string_lossy()));
        for x in ["", "https://", "file:///etc/passwd", "javascript:alert(1)", "--help", "https://a b", "/tidak/ada", "calc.exe", "codex://settings", "codex://new?prompt="] {
            assert!(!allowed(x), "{x}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn falls_back_until_one_works() {
        let c = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let w = Duration::from_millis(300);
        assert!(first(&[c(&["tidak-ada-program"]), c(&["false"]), c(&["true"])], w));
        assert!(first(&[c(&["sleep", "1"])], w), "yang masih jalan dianggap berhasil");
        assert!(!first(&[c(&["false"]), c(&["tidak-ada-program"])], w));
    }
}
