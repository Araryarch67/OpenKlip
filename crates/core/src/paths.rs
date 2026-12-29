use std::path::PathBuf;

/// `%APPDATA%\OpenKlip` di Windows, `~/.local/share/OpenKlip` di Linux.
/// Bisa ditimpa lewat variabel lingkungan `OPENKLIP_HOME`.
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("OPENKLIP_HOME") {
        return PathBuf::from(p);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("OpenKlip")
}

pub fn db_path() -> PathBuf {
    data_dir().join("openklip.db")
}
