//! Suara perpindahan (dihitung di sini) dan musik latar pilihan pengguna untuk video panjang. Tidak ada musik bawaan.

use crate::config::Settings;
use crate::proc;
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use std::time::Duration;

const RATE: usize = 48_000;

/// Derau yang selalu sama di setiap komputer.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

/// Desir singkat yang membesar lalu hilang, untuk perpindahan bagian.
fn whoosh() -> Vec<f64> {
    let len = (RATE as f64 * 0.7) as usize;
    let (mut n, mut low, mut band) = (Noise(0xD1B5_4A32_D192_ED03), 0.0, 0.0);
    (0..len).map(|i| {
        let p = i as f64 / len as f64;
        let shape = (std::f64::consts::PI * p.powf(0.8)).sin().max(0.0);
        // Saringan pita yang nadanya naik turun mengikuti bentuk suaranya.
        let f = 2.0 * (std::f64::consts::PI * (350.0 + 3200.0 * shape) / RATE as f64).sin();
        let high = n.next() - low - 0.7 * band;
        band += f * high;
        low += f * band;
        0.75 * band * shape * shape
    }).collect()
}

fn write_wav(path: &Path, x: &[f64]) -> Result<()> {
    let bytes = (x.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + bytes as usize);
    b.extend(b"RIFF");
    b.extend((36 + bytes).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend((RATE as u32).to_le_bytes());
    b.extend((RATE as u32 * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(bytes.to_le_bytes());
    for v in x {
        b.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("sementara");
    std::fs::write(&tmp, b)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn made(settings: &Settings, name: &str, f: fn() -> Vec<f64>) -> Result<PathBuf> {
    let p = std::path::absolute(settings.work_dir.join("efek").join(format!("{name}-1.wav")))?;
    if !p.exists() {
        write_wav(&p, &f())?;
    }
    Ok(p)
}

/// Berkas desir dan panjangnya.
pub fn swish(settings: &Settings) -> Result<(PathBuf, f64)> {
    Ok((made(settings, "desir", whoosh)?, 0.7))
}

/// Musik latar sepanjang `seconds`, diulang bila perlu. `None` = tanpa musik.
pub async fn bed(settings: &Settings, seconds: f64, out: &Path) -> Result<Option<PathBuf>> {
    let src = match settings.long_music.trim() {
        // "bawaan" pernah menjadi pilihan; pengaturan lama itu sekarang berarti tanpa musik.
        "" | "bawaan" => return Ok(None),
        p => PathBuf::from(p),
    };
    if !src.is_file() {
        bail!("berkas musik latar tidak ditemukan: {}", src.display());
    }
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-stream_loop", "-1", "-i"]).arg(&src).args(["-map", "0:a:0", "-t", &format!("{seconds:.3}"), "-af"])
        .arg(format!("loudnorm=I=-21:TP=-3:LRA=11,lowpass=f=9000,afade=t=in:d=0.4,afade=t=out:st={:.3}:d=2.5,aresample=48000,aformat=channel_layouts=stereo", (seconds - 2.5).max(0.0)))
        .args(["-c:a", "pcm_s16le"]).arg(out);
    proc::run(c, Duration::from_secs(600), "musik latar").await?;
    Ok(Some(std::path::absolute(out)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoosh_is_loud_enough_and_never_clips() {
        let peak = whoosh().iter().fold(0f64, |a, v| a.max(v.abs()));
        assert!(peak > 0.1 && peak < 1.0, "{peak}");
    }

    #[tokio::test]
    async fn there_is_no_music_unless_the_user_picks_one() {
        for m in ["", "bawaan"] {
            let s = Settings { long_music: m.into(), ..Default::default() };
            assert!(bed(&s, 5.0, Path::new("x.wav")).await.unwrap().is_none());
        }
        assert!(Settings::default().long_music.is_empty());
    }
}
