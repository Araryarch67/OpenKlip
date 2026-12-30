//! Kredensial di penyimpanan sistem: Windows Credential Manager, atau Secret Service di Linux.
//! Token tidak pernah ditulis ke SQLite atau log.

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

pub fn get(name: &str) -> Result<Option<String>> {
    if let Some(v) = fake_file(name, None) {
        return Ok(v);
    }
    if let Some(t) = fake() {
        return Ok(Some(t));
    }
    match entry(name)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e).context("membaca kredensial"),
    }
}

pub fn set(name: &str, value: &str) -> Result<()> {
    if fake_file(name, Some(Some(value))).is_some() || fake().is_some() {
        return Ok(());
    }
    entry(name)?.set_password(value).context("menyimpan kredensial")
}

pub fn delete(name: &str) -> Result<()> {
    if fake_file(name, Some(None)).is_some() || fake().is_some() {
        return Ok(());
    }
    match entry(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e).context("menghapus kredensial"),
    }
}
