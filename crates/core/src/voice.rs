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

fn installed(names: &[&str]) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    names.iter().flat_map(|n| dirs.iter().map(move |d| d.join(format!("{n}{}", std::env::consts::EXE_SUFFIX)))).find(|p| p.is_file())
}

/// Pembaca teks yang bisa dipakai di komputer ini, yang paling bagus lebih dulu.
pub fn engines(settings: &Settings) -> Vec<(&'static str, &'static str)> {
    let mut l = vec![];
    if !settings.voxcpm_command.trim().is_empty() {
        l.push(("voxcpm", "VoxCPM2"));
    }
    if cfg!(windows) {
        l.push(("windows", "Suara Windows"));
    }
    if installed(&["espeak-ng", "espeak"]).is_some() {
        l.push(("espeak", "eSpeak"));
    }
    l
}

// Kalimatnya dibaca dari berkas supaya tidak pernah menjadi bagian dari perintah.
const SAPI: &str = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
$v = $s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -eq 'id-ID' } | Select-Object -First 1; \
if ($v) { $s.SelectVoice($v.VoiceInfo.Name) }; $s.SetOutputToWaveFile((Join-Path (Get-Location) 'suara.wav')); \
$s.Speak([IO.File]::ReadAllText((Join-Path (Get-Location) 'teks.txt'), [Text.Encoding]::UTF8)); $s.Dispose()";

/// Ubah teks jadi suara dengan mesin lokal.
pub async fn speak(settings: &Settings, text: &str, engine: &str) -> Result<PathBuf> {
    let l = engines(settings);
    let Some(e) = l.iter().find(|e| engine.is_empty() || e.0 == engine) else {
        bail!("belum ada pembaca teks di komputer ini. Pasang eSpeak NG, atau isi perintah VoxCPM2 di Pengaturan");
    };
    let dir = std::path::absolute(settings.work_dir.join("suara-teks"))?;
    let work = dir.join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&work)?;
    let r = async {
        let wav = work.join("suara.wav");
        if e.0 == "voxcpm" {
            return synthesize_hook(settings, text, &work).await?.ok_or_else(|| anyhow::anyhow!("VoxCPM2 belum diatur"));
        }
        std::fs::write(work.join("teks.txt"), text)?;
        let mut c = if e.0 == "windows" {
            let mut c = proc::cmd("powershell");
            c.args(["-NoProfile", "-NonInteractive", "-Command", SAPI]);
            c
        } else {
            let mut c = proc::cmd(installed(&["espeak-ng", "espeak"]).as_deref().and_then(Path::to_str).unwrap_or("espeak-ng"));
            c.args(["-v", "id", "-s", "155", "-b", "1", "-f", "teks.txt", "-w", "suara.wav"]);
            c
        };
        c.current_dir(&work);
        proc::run(c, Duration::from_secs(600), "teks jadi suara").await?;
        Ok(wav)
    }.await;
    let out = dir.join(format!("bacaan-{}.wav", chrono::Utc::now().format("%Y%m%d-%H%M%S%3f")));
    let r = r.and_then(|p| match std::fs::metadata(&p) {
        Ok(m) if m.len() > 1000 => Ok(std::fs::rename(&p, &out)?),
        _ => bail!("pembaca teks tidak menghasilkan suara"),
    });
    let _ = std::fs::remove_dir_all(&work);
    r.map(|_| out)
}
