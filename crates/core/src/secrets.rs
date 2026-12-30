//! Kredensial di penyimpanan sistem: Windows Credential Manager, atau Secret Service di Linux.
//! Linux tanpa Secret Service memakai berkas pribadi. Token tidak pernah ditulis ke SQLite atau log.

use anyhow::{Context, Result};

const SERVICE: &str = "OpenKlip";
pub const OPENPOST_TOKEN: &str = "openpost-token";

fn entry(name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, name).context("penyimpanan kredensial sistem tidak tersedia")
}

/// Build uji bisa memakai token palsu tanpa menyentuh penyimpanan kredensial asli.
fn fake() -> Option<String> {
    if cfg!(debug_assertions) { std::env::var("OPENKLIP_UJI_TOKEN").ok() } else { None }
}

/// Build uji juga bisa menyimpan rahasia palsu di satu berkas JSON.
fn fake_file(name: &str, change: Option<Option<&str>>) -> Option<Option<String>> {
    let p = if cfg!(debug_assertions) { std::env::var("OPENKLIP_UJI_RAHASIA").ok()? } else { return None };
    let mut m: std::collections::BTreeMap<String, String> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    match change {
        Some(Some(v)) => m.insert(name.into(), v.into()),
        Some(None) => m.remove(name),
        None => return Some(m.get(name).cloned()),
    };
    std::fs::write(&p, serde_json::to_vec(&m).ok()?).ok()?;
    Some(None)
}

/// Cadangan untuk Linux tanpa Secret Service (banyak window manager tidak memasangnya): satu berkas yang hanya bisa
/// dibaca pemilik akun komputer ini. Tidak dipakai bila layanannya ada tapi menolak atau terkunci.
#[cfg(unix)]
mod local {
    use anyhow::{Context, Result};
    use std::collections::BTreeMap;
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    static LOCK: Mutex<()> = Mutex::new(());

    pub fn path() -> PathBuf {
        crate::paths::data_dir().join("rahasia.json")
    }

    /// Tidak ada layanan penyimpan sandi sama sekali di sesi ini.
    pub fn missing(e: &keyring::Error) -> bool {
        absent(&format!("{e} {e:?}").to_lowercase())
    }

    pub fn absent(t: &str) -> bool {
        ["not activatable", "serviceunknown", "not provided by any", "unable to autolaunch", "failed to connect to socket", "no such file or directory", "namehasnoowner"].iter().any(|x| t.contains(x))
    }

    fn all(p: &Path) -> Result<BTreeMap<String, String>> {
        match std::fs::read(p) {
            Ok(b) => serde_json::from_slice(&b).context("berkas rahasia.json rusak"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(e).context("membaca rahasia.json"),
        }
    }

    pub fn get(p: &Path, name: &str) -> Result<Option<String>> {
        let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        Ok(all(p)?.remove(name))
    }

    pub fn put(p: &Path, name: &str, value: Option<&str>) -> Result<()> {
        let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = all(p)?;
        let same = match value {
            Some(v) => m.insert(name.into(), v.into()).as_deref() == Some(v),
            None => m.remove(name).is_none(),
        };
        if same {
            return Ok(());
        }
        if m.is_empty() {
            return std::fs::remove_file(p).context("menghapus rahasia.json");
        }
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = p.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        let write = || -> Result<()> {
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
            f.write_all(&serde_json::to_vec(&m)?)?;
            f.sync_all()?;
            Ok(std::fs::rename(&tmp, p)?)
        };
        write().inspect_err(|_| drop(std::fs::remove_file(&tmp))).context("menyimpan rahasia.json")
    }
}

/// Kredensial sedang disimpan di berkas karena komputer ini tidak punya penyimpan sandi.
pub fn in_file() -> bool {
    #[cfg(unix)]
    return local::path().exists();
    #[cfg(not(unix))]
    false
}

pub fn get(name: &str) -> Result<Option<String>> {
    if let Some(v) = fake_file(name, None) {
        return Ok(v);
    }
    if let Some(t) = fake() {
        return Ok(Some(t));
    }
    let r = keyring::Entry::new(SERVICE, name).and_then(|e| e.get_password());
    #[cfg(unix)]
    match &r {
        Err(keyring::Error::NoEntry) => {
            let v = local::get(&local::path(), name)?;
            // Layanannya sekarang ada: pindahkan ke sana.
            if let Some(v) = &v && entry(name)?.set_password(v).is_ok() {
                local::put(&local::path(), name, None)?;
            }
            return Ok(v);
        }
        Err(e) if local::missing(e) => return local::get(&local::path(), name),
        _ => {}
    }
    match r {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e).context(CLOSED),
    }
}

const CLOSED: &str = "penyimpan sandi komputer ini tidak bisa dibuka. Buka kuncinya dulu, lalu coba lagi";

pub fn set(name: &str, value: &str) -> Result<()> {
    if fake_file(name, Some(Some(value))).is_some() || fake().is_some() {
        return Ok(());
    }
    let r = keyring::Entry::new(SERVICE, name).and_then(|e| e.set_password(value));
    #[cfg(unix)]
    match &r {
        Ok(()) => return local::put(&local::path(), name, None),
        Err(e) if local::missing(e) => return local::put(&local::path(), name, Some(value)),
        _ => {}
    }
    r.context(CLOSED)
}

pub fn delete(name: &str) -> Result<()> {
    if fake_file(name, Some(None)).is_some() || fake().is_some() {
        return Ok(());
    }
    #[cfg(unix)]
    local::put(&local::path(), name, None)?;
    match keyring::Entry::new(SERVICE, name).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        #[cfg(unix)]
        Err(e) if local::missing(&e) => Ok(()),
        Err(e) => Err(e).context(CLOSED),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::local::*;
    use std::os::unix::fs::PermissionsExt;

    /// Dijalankan dengan bus tanpa layanan apa pun: `OPENKLIP_HOME` sementara dan `DBUS_SESSION_BUS_ADDRESS` kosong isinya.
    #[test]
    #[ignore = "butuh bus D-Bus tanpa Secret Service"]
    fn works_without_secret_service() {
        let n = "uji-tanpa-layanan";
        println!("galat asli: {:?}", keyring::Entry::new(super::SERVICE, n).and_then(|e| e.set_password("x")));
        super::set(n, "nilai").unwrap();
        assert!(super::in_file());
        assert_eq!(super::get(n).unwrap().as_deref(), Some("nilai"));
        super::delete(n).unwrap();
        assert!(!super::in_file() && super::get(n).unwrap().is_none());
    }

    #[test]
    fn only_a_missing_service_counts_as_missing() {
        // Kalimat dari dbus-broker dan dbus-daemon.
        for t in ["platform secure storage failure: dbus error: the name is not activatable", "the name org.freedesktop.secrets was not provided by any .service files"] {
            assert!(absent(t), "{t}");
        }
        for t in ["couldn't access platform secure storage: prompt dismissed", "the collection is locked"] {
            assert!(!absent(t), "{t}");
        }
    }

    #[test]
    fn fallback_file_is_private_and_cleans_up() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a/rahasia.json");
        assert_eq!(get(&p, "x").unwrap(), None);
        put(&p, "x", Some("satu")).unwrap();
        put(&p, "y", Some("dua")).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!((get(&p, "x").unwrap().as_deref(), get(&p, "y").unwrap().as_deref()), (Some("satu"), Some("dua")));
        put(&p, "x", None).unwrap();
        put(&p, "y", None).unwrap();
        assert!(!p.exists() && std::fs::read_dir(p.parent().unwrap()).unwrap().next().is_none());
        std::fs::write(&p, "rusak").unwrap();
        assert!(put(&p, "x", Some("baru")).is_err(), "berkas rusak tidak boleh ditimpa");
    }
}
