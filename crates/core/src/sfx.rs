//! Efek suara penutup klip: bawaan (dibuat FFmpeg, bebas dipakai) dan suara milik pengguna di folder `efek-suara`.

use crate::config::Settings;
use crate::{paths, proc, render};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

const EXT: [&str; 7] = ["mp3", "wav", "m4a", "aac", "ogg", "flac", "opus"];
/// Pilih bergantian tiap klip.
pub const RANDOM: &str = "acak";

/// (id, nama, panjang, rumus aevalsrc, filter tambahan)
const BUILTIN: [(&str, &str, f64, &str, &str); 5] = [
    ("dentuman", "Dentuman", 2.4,
        "0.9*atan(3*sin(2*PI*(62*t+6*(1-exp(-12*t)))))*exp(-2.2*t)+0.5*sin(2*PI*186*t)*exp(-7*t)+0.35*(random(0)*2-1)*exp(-45*t)",
        "lowpass=f=1800,aecho=0.8:0.5:90|170:0.3|0.2"),
    ("terompet", "Terompet heboh", 1.7,
        "0.45*(between(t,0,0.16)+between(t,0.24,0.40)+between(t,0.48,1.45))*(mod(t*466,1)+mod(t*587,1)+mod(t*698,1)-1.5)",
        "lowpass=f=5200,aecho=0.8:0.4:60:0.25"),
    ("gagal", "Yah, gagal", 2.7,
        "0.6*(between(t,0,0.42)*atan(4*sin(2*PI*311*t))+between(t,0.5,0.92)*atan(4*sin(2*PI*294*t))+between(t,1,1.42)*atan(4*sin(2*PI*277*t))\
+gte(t,1.5)*exp(-1.6*(t-1.5))*atan(4*sin(2*PI*262*t+5*sin(2*PI*6*t))))",
        "lowpass=f=2200"),
    ("jeng", "Jeng jeng jeng", 2.6,
        "0.32*(between(t,0,0.3)*exp(-3*t)+between(t,0.42,0.72)*exp(-3*(t-0.42))+gte(t,0.84)*exp(-1.8*(t-0.84)))\
*(atan(5*sin(2*PI*147*t))+atan(5*sin(2*PI*175*t))+atan(5*sin(2*PI*208*t)))",
        "lowpass=f=3200,aecho=0.8:0.5:110:0.3"),
    ("ting", "Ting!", 1.6,
        "0.5*sin(2*PI*1568*t)*exp(-3*t)+0.3*sin(2*PI*3136*t)*exp(-5*t)+0.15*sin(2*PI*4710*t)*exp(-8*t)", "aecho=0.8:0.4:70:0.25"),
];

pub fn dir() -> PathBuf {
    paths::data_dir().join("efek-suara")
}

fn own(dir: &Path) -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXT.contains(&e.to_lowercase().as_str())))
        .collect();
    l.sort();
    l
}

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Pilihan untuk layar pengaturan.
pub fn list() -> Value {
    let mut l = vec![json!({"id":RANDOM,"name":"Acak"}), json!({"id":"","name":"Tidak ada"})];
    l.extend(own(&dir()).iter().map(|p| json!({"id":file_name(p),"name":p.file_stem().unwrap_or_default().to_string_lossy()})));
    l.extend(BUILTIN.iter().map(|b| json!({"id":b.0,"name":b.1})));
    json!(l)
}

/// Salin suara pilihan pengguna ke folder efek suara; hasilnya nama yang dipakai di pengaturan.
pub fn add(src: &Path) -> Result<String> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !src.is_file() || !EXT.contains(&ext.as_str()) {
        bail!("pilih berkas suara (MP3, WAV, M4A, OGG, atau FLAC)");
    }
    let (d, name) = (dir(), file_name(src));
    std::fs::create_dir_all(&d)?;
    let to = d.join(&name);
    if to.exists() && std::fs::read(&to)? != std::fs::read(src)? {
        bail!("sudah ada efek suara bernama {name}");
    }
    if !to.exists() {
        std::fs::copy(src, &to).context("menyalin efek suara")?;
    }
    Ok(name)
}

fn choose(choice: &str, seed: u64, own: &[PathBuf]) -> Option<Result<PathBuf, usize>> {
    match choice {
        "" => None,
        // Suara milik pengguna didahulukan; bawaan hanya dipakai selama foldernya kosong.
        RANDOM if own.is_empty() => Some(Err(seed as usize % BUILTIN.len())),
        RANDOM => Some(Ok(own[seed as usize % own.len()].clone())),
        c => own.iter().find(|p| file_name(p) == c).map(|p| Ok(p.clone())).or_else(|| BUILTIN.iter().position(|b| b.0 == c).map(Err)),
    }
}

/// Berkas efek suara untuk satu klip beserta panjangnya.
pub async fn resolve(settings: &Settings, seed: u64) -> Result<Option<(PathBuf, f64)>> {
    let p = match choose(&settings.end_sfx, seed, &own(&dir())) {
        None => return Ok(None),
        Some(Ok(p)) => tidy(settings, &p).await?,
        Some(Err(i)) => builtin(settings, i).await?,
    };
    let len = render::audio_duration(settings, &p).await?;
    Ok(Some((std::path::absolute(p)?, len)))
}

/// Suara pengguna: buang hening di awal dan samakan kerasnya supaya masuk tepat waktu.
async fn tidy(settings: &Settings, src: &Path) -> Result<PathBuf> {
    let m = std::fs::metadata(src)?;
    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let stem: String = file_name(src).chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let d = settings.work_dir.join("efek");
    let out = d.join(format!("{stem}-{}-{at}.wav", m.len()));
    if out.exists() {
        return Ok(out);
    }
    std::fs::create_dir_all(&d)?;
    let tmp = d.join(format!("{stem}-sementara.wav"));
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-i"]).arg(src).args(["-map", "0:a:0", "-t", "15", "-af",
        "silenceremove=start_periods=1:start_threshold=-42dB,loudnorm=I=-13:TP=-1.5:LRA=11,aresample=48000,aformat=channel_layouts=stereo", "-c:a", "pcm_s16le"])
        .arg(&tmp);
    proc::run(c, Duration::from_secs(60), "FFmpeg efek suara").await?;
    std::fs::rename(&tmp, &out)?;
    Ok(out)
}

async fn builtin(settings: &Settings, i: usize) -> Result<PathBuf> {
    let (id, _, len, expr, post) = BUILTIN[i];
    let d = settings.work_dir.join("efek");
    let out = d.join(format!("{id}-1.wav"));
    if out.exists() {
        return Ok(out);
    }
    std::fs::create_dir_all(&d)?;
    let tmp = d.join(format!("{id}-sementara.wav"));
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("aevalsrc='{expr}':s=48000:d={len}"), "-af"])
        .arg(format!("{post},alimiter=limit=0.8,afade=t=out:st={:.2}:d=0.25,aformat=channel_layouts=stereo", len - 0.25))
        .args(["-t", &len.to_string(), "-c:a", "pcm_s16le"])
        .arg(&tmp);
    proc::run(c, Duration::from_secs(60), "FFmpeg efek suara").await?;
    std::fs::rename(&tmp, &out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_prefers_own_sounds() {
        let own = [PathBuf::from("a/get-out.mp3"), PathBuf::from("a/huh.mp3")];
        assert_eq!(choose(RANDOM, 3, &own), Some(Ok(own[1].clone())));
        assert_eq!(choose(RANDOM, 7, &[]), Some(Err(2)));
        assert_eq!(choose("get-out.mp3", 0, &own), Some(Ok(own[0].clone())));
        assert_eq!(choose("ting", 0, &own), Some(Err(4)));
        assert_eq!(choose("", 0, &own), None);
        assert_eq!(choose("sudah-dihapus.mp3", 0, &own), None);
    }

    #[tokio::test]
    async fn builtins_render() {
        let t = std::env::temp_dir().join(format!("openklip-efek-{}", std::process::id()));
        let s = Settings { work_dir: t.clone(), ..Default::default() };
        for i in 0..BUILTIN.len() {
            let p = builtin(&s, i).await.unwrap();
            assert!((render::audio_duration(&s, &p).await.unwrap() - BUILTIN[i].2).abs() < 0.1);
        }
        let _ = std::fs::remove_dir_all(t);
    }
}
