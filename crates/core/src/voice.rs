//! Hook suara berbahasa Indonesia dengan VoxCPM2 lokal (proses anak).

use crate::config::Settings;
use crate::proc;
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Hasilkan WAV hook. `Ok(None)` jika VoxCPM2 belum diatur (hook tampil sebagai teks saja).
pub async fn synthesize_hook(settings: &Settings, text: &str, work: &Path) -> Result<Option<PathBuf>> {
    if settings.voxcpm_command.trim().is_empty() {
        return Ok(None);
    }
    std::fs::create_dir_all(work)?;
    let text_file = work.join("hook.txt");
    let out = work.join("hook_voice.wav");
    let _ = std::fs::remove_file(&out);
    std::fs::write(&text_file, text)?;
    let c = proc::template_command(&settings.voxcpm_command, &[
        ("text_file", &text_file.to_string_lossy()),
        ("text", text),
        ("output", &out.to_string_lossy()),
    ])?;
    proc::run(c, Duration::from_secs(600), "VoxCPM2").await?;
    match std::fs::metadata(&out) {
        Ok(m) if m.len() > 1000 => Ok(Some(out)),
        _ => bail!("VoxCPM2 tidak menghasilkan audio di {}", out.display()),
    }
}
