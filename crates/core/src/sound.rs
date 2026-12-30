//! Suara: olahan per klip, mixer, dan satu campuran akhir yang dipakai pratinjau maupun hasil ekspor.

use crate::config::Settings;
use crate::editor::{Doc, VideoItem};
use crate::fx::{self, AudioFx};
use crate::proc;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Olahan suara lanjutan. Kekuatan 0–1, 0 = mati.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    /// -1 kiri, 1 kanan.
    pub pan: f64,
    /// Penguatan tiap `BANDS`, dalam dB.
    pub bands: [f64; 6],
    pub gate: f64,
    pub comp: f64,
    pub deess: f64,
    pub dereverb: f64,
    pub reverb: f64,
    pub delay: f64,
    pub limiter: bool,
    /// Nada dalam semitone; kecepatannya tetap.
    pub pitch: f64,
    /// Pengubah suara, lihat `CHARACTERS`.
    pub character: String,
    /// Samakan kerasnya ke angka LUFS ini; 0 = biarkan.
    pub lufs: f64,
    /// Bagian yang diambil: "", vokal, atau musik.
    pub stem: String,
    /// Keyframe volume: [detik dari awal klip, dB].
    pub curve: Vec<[f64; 2]>,
}

pub const BANDS: [f64; 6] = [60.0, 170.0, 500.0, 1500.0, 4000.0, 11000.0];

pub const CHARACTERS: &[(&str, &str, &str)] = &[
    ("tupai", "Chipmunk", ""), ("raksasa", "Monster", "bass=g=5:f=100,aecho=0.9:0.6:40:0.25"),
    ("robot", "Robot", "afftfilt=real='hypot(re,im)*sin(0)':imag='hypot(re,im)*cos(0)':win_size=512:overlap=0.75,volume=11dB,alimiter=limit=0.9:level=false"),
    ("alien", "Alien", "afreqshift=shift=140,vibrato=f=8:d=0.4"),
    ("walkie", "Walkie-talkie", "highpass=f=500,lowpass=f=2800,acrusher=level_in=1:level_out=1:bits=8:mode=log:aa=1,acompressor=ratio=8:threshold=0.06:makeup=2,volume=6dB,alimiter=limit=0.9:level=false"),
    ("megafon", "Megafon", "highpass=f=600,lowpass=f=4000,acompressor=ratio=10:threshold=0.05:makeup=3,aecho=0.9:0.5:22:0.3,volume=11dB,alimiter=limit=0.9:level=false"),
    ("gua", "Dalam gua", "aecho=0.8:0.8:90|180|310|470:0.45|0.32|0.22|0.14"),
    ("mimpi", "Mimpi", "lowpass=f=3500,chorus=0.6:0.8:45|60:0.4|0.32:0.25|0.4:2|1.3,aecho=0.8:0.7:120|240:0.3|0.2"),
];

/// Kerasnya hasil akhir: (id, nama, LUFS).
pub const LOUDS: &[(&str, &str, f64)] = &[("", "YouTube, TikTok, Reels (-14)", -14.0), ("podcast", "Podcast (-16)", -16.0), ("tv", "TV (-23)", -23.0), ("asli", "Biarkan apa adanya", 0.0)];

/// Isi tengah gambar stereo. FFmpeg lama belum punya filternya, jadi di sana cukup jumlah kedua sisi.
const CENTER: &str = "dialoguenhance=original=0:enhance=1:voice=8,pan=stereo|c0=0.75*FC|c1=0.75*FC";
const CENTER_OLD: &str = "pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,lowpass=f=7000";

/// Rasio frekuensi dari pergeseran nada, tanpa mengubah panjang.
fn pitched(semi: f64) -> String {
    let r = 2f64.powf(semi / 12.0);
    format!("asetrate={:.0},aresample=48000,{}", 48000.0 * r, fx::atempo(1.0 / r))
}

impl Sound {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn checked(mut self) -> Result<Self> {
        for x in [&mut self.gate, &mut self.comp, &mut self.deess, &mut self.dereverb, &mut self.reverb, &mut self.delay] {
            *x = x.clamp(0.0, 1.0);
        }
        self.pan = self.pan.clamp(-1.0, 1.0);
        self.pitch = self.pitch.clamp(-12.0, 12.0);
        self.bands = self.bands.map(|b| b.clamp(-18.0, 18.0));
        if self.lufs != 0.0 {
            self.lufs = self.lufs.clamp(-40.0, -8.0);
        }
        if !self.character.is_empty() && !CHARACTERS.iter().any(|c| c.0 == self.character) {
            bail!("pengubah suara '{}' tidak dikenal", self.character);
        }
        if !["", "vokal", "musik"].contains(&self.stem.as_str()) {
            bail!("stem harus kosong, vokal, atau musik");
        }
        if self.curve.len() > 200 || self.curve.iter().flatten().any(|x| !x.is_finite()) {
            bail!("keyframe volume tidak valid");
        }
        self.curve.iter_mut().for_each(|p| p[1] = p[1].clamp(-60.0, 20.0));
        self.curve.sort_by(|a, b| a[0].total_cmp(&b[0]));
        self.curve.dedup_by(|a, b| a[0] - b[0] < 0.02);
        Ok(self)
    }

    pub fn shift(&mut self, d: f64) {
        self.curve.iter_mut().for_each(|p| p[0] += d);
    }

    /// Lanjutkan keyframe volume dengan milik klip berikutnya yang dilebur di detik `at`.
    pub fn append(&mut self, b: &Sound, at: f64) {
        if self.curve.is_empty() && b.curve.is_empty() {
            return;
        }
        let (end, start) = (self.level(at), b.level(0.0));
        self.curve.retain(|p| p[0] < at - 0.01);
        self.curve.push([at, end]);
        if (end - start).abs() > 0.1 {
            self.curve.push([at + 0.03, start]);
        }
        self.curve.extend(b.curve.iter().map(|p| [p[0] + at, p[1]]).filter(|p| p[0] > at + 0.03));
    }

    /// Volume pada detik `t` klip, dalam dB.
    pub fn level(&self, t: f64) -> f64 {
        let Some(i) = self.curve.iter().position(|p| p[0] > t) else { return self.curve.last().map_or(0.0, |p| p[1]) };
        if i == 0 {
            return self.curve[0][1];
        }
        let (a, b) = (self.curve[i - 1], self.curve[i]);
        a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]).max(1e-6)
    }

    fn curve_filter(&self) -> Option<String> {
        let last = self.curve.last()?;
        let mut e = format!("{:.3}", last[1]);
        for w in self.curve.windows(2).rev() {
            e = format!("if(lt(t,{:.4}),{:.3}+({:.5})*(t-({:.4})),{e})", w[1][0], w[0][1], (w[1][1] - w[0][1]) / (w[1][0] - w[0][0]).max(1e-6), w[0][0]);
        }
        let first = self.curve[0];
        Some(format!("asetnsamples=n=480,volume='pow(10,(if(lt(t,{:.4}),{:.3},{e}))/20)':eval=frame", first[0], first[1]))
    }

    /// Bagian sebelum dan sesudah olahan lama (noise reduction, perjelas, equalizer).
    pub fn filters(&self) -> (Vec<String>, Vec<String>) {
        let (mut a, mut f) = (vec![], vec![]);
        match self.stem.as_str() {
            // Vokal hampir selalu di tengah gambar stereo; sisanya ada di samping.
            "vokal" => a.push(format!("{CENTER},highpass=f=110")),
            "musik" => a.push("pan=stereo|c0=0.8*c0-0.72*c1|c1=0.8*c1-0.72*c0".into()),
            _ => {}
        }
        if self.dereverb > 0.0 {
            // Ekor gema lebih pelan dari ucapannya, jadi yang pelan ditekan dengan cepat.
            a.push(format!("agate=threshold=0.05:ratio={:.2}:range={:.3}:attack=4:release=90:knee=4,equalizer=f=350:t=q:w=1.2:g={:.1}", 1.5 + 3.0 * self.dereverb, 1.0 - 0.9 * self.dereverb, -4.0 * self.dereverb));
        }
        if self.gate > 0.0 {
            a.push(format!("agate=threshold={:.4}:ratio=6:range=0.02:attack=8:release=220", 0.004 + 0.05 * self.gate * self.gate));
        }
        for (g, hz) in self.bands.iter().zip(BANDS).filter(|x| *x.0 != 0.0) {
            f.push(format!("equalizer=f={hz}:t=o:w=1.4:g={g:.1}"));
        }
        if self.deess > 0.0 {
            f.push(format!("deesser=i={:.2}:m=0.5:f=0.5", self.deess));
        }
        if self.comp > 0.0 {
            f.push(format!("acompressor=threshold={:.4}:ratio={:.2}:attack=10:release=180:makeup={:.2}", 0.25 - 0.2 * self.comp, 1.5 + 6.5 * self.comp, 1.0 + 2.0 * self.comp));
        }
        let semi = self.pitch + match self.character.as_str() { "tupai" => 7.0, "raksasa" => -6.0, _ => 0.0 };
        if semi != 0.0 {
            f.push(pitched(semi));
        }
        if let Some(c) = CHARACTERS.iter().find(|c| c.0 == self.character && !c.2.is_empty()) {
            f.push(c.2.into());
        }
        if self.delay > 0.0 {
            f.push(format!("aecho=1:0.75:280|560|840:{:.3}|{:.3}|{:.3}", 0.6 * self.delay, 0.36 * self.delay, 0.2 * self.delay));
        }
        if self.reverb > 0.0 {
            let l = [(23, 0.5), (37, 0.45), (53, 0.4), (79, 0.34), (113, 0.28), (167, 0.2), (241, 0.13), (331, 0.08)];
            let (d, g): (Vec<String>, Vec<String>) = l.iter().map(|(d, g)| (d.to_string(), format!("{:.3}", g * self.reverb))).unzip();
            f.push(format!("aecho=1:0.65:{}:{}", d.join("|"), g.join("|")));
        }
        if self.lufs != 0.0 {
            f.push(format!("loudnorm=I={:.1}:TP=-1.5:LRA=11,aresample=48000", self.lufs));
        }
        if self.pan != 0.0 {
            let p = self.pan.abs();
            // Sisi yang ditinggalkan ikut dipindah separuh, supaya isinya tidak hilang.
            f.push(if self.pan > 0.0 { format!("pan=stereo|c0={:.3}*c0|c1={:.3}*c1+{:.3}*c0", 1.0 - p, 1.0 - p / 2.0, p / 2.0) } else { format!("pan=stereo|c0={:.3}*c0+{:.3}*c1|c1={:.3}*c1", 1.0 - p / 2.0, p / 2.0, 1.0 - p) });
        }
        f.extend(self.curve_filter());
        if self.limiter {
            f.push("alimiter=limit=0.8:attack=5:release=60:level=false".into());
        }
        (a, f)
    }
}

/// Satu sumber suara di campuran.
#[derive(Debug, Serialize)]
struct Part {
    src: String,
    stamp: u64,
    inp: f64,
    span: f64,
    dur: f64,
    start: f64,
    gain: f64,
    duck: bool,
    /// Perubahan waktu: kecepatan, ruas ramp (waktu sumber, waktu klip), dan mundur.
    speed: f64,
    knots: Vec<(f64, f64)>,
    reverse: bool,
    fx: AudioFx,
    /// Melebur ke tetangganya di transisi.
    ease: (f64, f64),
}

const EASE: f64 = 0.16;

fn parts(doc: &Doc) -> Vec<Part> {
    let mut l = vec![];
    let part = |src: &str, inp: f64, dur: f64, start: f64, gain: f64, fx: AudioFx| Part { src: src.into(), stamp: fx::stamp(src), inp, span: dur, dur, start, gain, duck: false, speed: 1.0, knots: vec![], reverse: false, fx, ease: (0.0, 0.0) };
    let joined = |i: usize| doc.video.get(i).is_some_and(|v| v.transition.is_some()) && i + 1 < doc.video.len();
    for (i, v) in doc.video.iter().enumerate().filter(|(_, v)| !v.src.is_empty() && v.has_audio && !v.muted) {
        let (before, after) = (i > 0 && joined(i - 1), joined(i));
        let (pre, post) = room(v, if before { EASE } else { 0.0 }, if after { EASE } else { 0.0 });
        let (span, dur) = (v.span() + (pre + post) * v.fx.speed, v.dur + pre + post);
        let mut fx = v.fx.audio();
        fx.sound.shift(pre);
        l.push(Part {
            span, speed: v.fx.speed, knots: fx::knots(&v.fx, v.span(), v.dur), reverse: v.fx.reverse, ease: (if before { pre.max(0.02) } else { 0.0 }, if after { post.max(0.02) } else { 0.0 }),
            ..part(&v.src, v.inp - pre * v.fx.speed, dur, v.start - pre, v.gain_db + doc.tracks.video.gain_db, fx)
        });
    }
    for o in doc.overlay.iter().filter(|o| o.video && o.has_audio && !o.muted) {
        l.push(part(&o.src, o.inp, o.dur, o.start, o.gain_db + doc.tracks.overlay.gain_db, AudioFx::default()));
    }
    for a in &doc.audio {
        l.push(Part { duck: a.duck, ..part(&a.src, a.inp, a.dur, a.start, a.gain_db + doc.tracks.audio.gain_db, a.fx.clone()) });
    }
    l
}

/// Sisa rekaman di luar potongan yang bisa ikut terdengar selama transisi.
fn room(v: &VideoItem, pre: f64, post: f64) -> (f64, f64) {
    if v.fx.reverse || !v.fx.ramp.is_empty() || v.fx.fade_in > 0.0 || v.fx.fade_out > 0.0 {
        return (0.0, 0.0);
    }
    (pre.min(v.inp / v.fx.speed), post.min(((v.src_dur - v.inp - v.span()) / v.fx.speed).max(0.0)))
}

/// Letak campuran untuk dokumen ini. `doc` belum disaring mute dan solo.
pub fn mix_path(settings: &Settings, doc: &Doc) -> Result<PathBuf> {
    let d = doc.effective();
    fx::cache(settings, &(parts(&d), d.duration(), &d.loudness, "campur2"), "", "flac")
}

/// Campur semua suara di timeline menjadi satu berkas sepanjang dokumennya, tanpa membuka gambarnya. Kalau dicampur
/// bersamaan dengan gambar, FFmpeg membaca semua potongan sekaligus dan memorinya bisa habis beberapa GB.
pub async fn mix(settings: &Settings, doc: &Doc) -> Result<PathBuf> {
    let out = mix_path(settings, doc)?;
    if out.exists() {
        return Ok(out);
    }
    let doc = doc.effective();
    let total = doc.duration();
    let mut c = proc::cmd(&settings.ffmpeg_path);
    let work = fx::tempdir(settings)?;
    c.current_dir(work.path()).args(["-v", "error", "-y"]);
    let (mut fc, mut voice, mut music) = (String::new(), vec![], vec![]);
    let list = parts(&doc);
    for (n, p) in list.iter().enumerate() {
        c.args(["-vn", "-ss", &format!("{:.4}", p.inp.max(0.0)), "-t", &format!("{:.4}", p.span), "-i"]).arg(std::path::absolute(&p.src)?);
        let mut f = format!("[{n}:a]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,atrim=0:{:.4},asetpts=PTS-STARTPTS", p.span);
        if p.reverse {
            f += ",areverse";
        }
        if p.speed != 1.0 || !p.knots.is_empty() {
            f += &format!(",{}", fx::tempo(p.speed, &p.knots, &format!("p{n}")));
        }
        f += &format!(",atrim=0:{:.4},asetpts=PTS-STARTPTS,{}", p.dur, p.fx.chain(p.dur));
        if p.ease.0 > 0.0 {
            f += &format!(",afade=t=in:d={:.3}", p.ease.0);
        }
        if p.ease.1 > 0.0 {
            f += &format!(",afade=t=out:st={:.4}:d={:.3}", p.dur - p.ease.1, p.ease.1);
        }
        let ms = (p.start.max(0.0) * 1000.0).round();
        fc += &format!("{f},atrim=0:{:.4},volume={}dB,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,adelay={ms}|{ms}[m{n}];", p.dur, p.gain);
        if p.duck { &mut music } else { &mut voice }.push(format!("[m{n}]"));
    }
    let join = |l: &[String], extra: &str| format!("{}{extra}amix=inputs={}:normalize=0:duration=longest", l.concat(), l.len() + usize::from(!extra.is_empty()));
    fc += &format!("anullsrc=r=48000:cl=stereo,atrim=0:{total:.4}[sil];");
    if music.is_empty() || voice.is_empty() {
        voice.append(&mut music);
        fc += &join(&voice, "[sil]");
    } else {
        // Musik dipelankan mengikuti suara utama.
        fc += &format!("{},asplit[vo1][vo2];{}[mu];", join(&voice, "[sil]"), join(&music, ""));
        fc += "[mu][vo2]sidechaincompress=threshold=0.03:ratio=9:attack=60:release=500[mud];[vo1][mud]amix=inputs=2:normalize=0:duration=first";
    }
    let target = LOUDS.iter().find(|l| l.0 == doc.loudness).map_or(-14.0, |l| l.2);
    fc += &match (list.is_empty(), target != 0.0) {
        (true, _) => String::new(),
        (_, true) => format!(",loudnorm=I={target}:TP=-1.5,aresample=48000"),
        // Tanpa penyamaan pun puncaknya tidak boleh pecah.
        _ => ",alimiter=limit=0.95:level=false".into(),
    };
    fc += &format!(",apad,atrim=0:{total:.4}[ao]");
    if proc::ffmpeg_major(&settings.ffmpeg_path).await.is_some_and(|m| m < 6) {
        fc = fc.replace(CENTER, CENTER_OLD);
    }
    std::fs::write(work.path().join("suara.txt"), &fc)?;
    let flag = proc::filter_file(&settings.ffmpeg_path).await;
    c.args([flag, "suara.txt", "-map", "[ao]", "-c:a", "flac", "-sample_fmt", "s16", "-compression_level", "3", "hasil.flac"]);
    proc::run(c, Duration::from_secs(3600), "FFmpeg suara").await?;
    std::fs::rename(work.path().join("hasil.flac"), &out)?;
    tidy(&out);
    Ok(out)
}

/// Tiap suntingan menghasilkan campuran baru; cukup beberapa yang terakhir disimpan.
fn tidy(new: &Path) {
    let Some(dir) = new.parent() else { return };
    let mut l: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "flac"))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).collect();
    l.sort();
    let n = l.len().saturating_sub(6);
    for (_, p) in l.into_iter().take(n).filter(|x| x.1 != new) {
        let _ = std::fs::remove_file(p);
    }
}

impl Doc {
    fn sound_mut(&mut self, id: u32) -> Result<(f64, f64, &mut Sound)> {
        if let Some(v) = self.video.iter_mut().find(|v| v.id == id && v.has_audio) {
            return Ok((v.start, v.dur, &mut v.fx.sound));
        }
        let a = self.audio.iter_mut().find(|a| a.id == id).context("pilih klip yang punya suara")?;
        Ok((a.start, a.dur, &mut a.fx.sound))
    }

    /// Keyframe volume di waktu `t` pada timeline: `add` (dengan `db`), `delete`, atau `clear`.
    pub fn volume_key(&mut self, id: u32, t: f64, action: &str, db: Option<f64>) -> Result<()> {
        let (start, dur, s) = self.sound_mut(id)?;
        let u = t - start;
        match action {
            "add" => {
                if !(-0.01..=dur + 0.01).contains(&u) {
                    bail!("letakkan playhead di atas klip yang dipilih dulu");
                }
                let v = db.unwrap_or_else(|| s.level(u));
                s.curve.retain(|p| (p[0] - u).abs() > 0.05);
                s.curve.push([u, v]);
            }
            "delete" => {
                let n = s.curve.len();
                s.curve.retain(|p| (p[0] - u).abs() > 0.05);
                if n == s.curve.len() {
                    bail!("tidak ada keyframe volume di sini");
                }
            }
            "clear" => s.curve.clear(),
            _ => bail!("action harus add, delete, atau clear"),
        }
        *s = s.clone().checked()?;
        Ok(())
    }

    /// Potong mengikuti ketukan. `fit` memendekkan tiap klip sampai ujungnya jatuh di ketukan; selain itu klip dibelah di ketukan.
    pub fn beat_cut(&mut self, beats: &[f64], every: usize, fit: bool) -> Result<usize> {
        let beats: Vec<f64> = beats.iter().step_by(every.clamp(1, 16)).copied().take(400).collect();
        let mut n = 0;
        if fit {
            let ids: Vec<u32> = self.video.iter().map(|v| v.id).collect();
            for id in ids {
                let Some(v) = self.video.iter().find(|v| v.id == id) else { continue };
                let (s, e) = (v.start, v.start + v.dur);
                if let Some(b) = beats.iter().rev().find(|b| **b > s + 0.35 && **b < e - 0.02) {
                    self.trim_one(id, false, *b)?;
                    n += 1;
                }
            }
        } else {
            for b in beats.iter().rev() {
                if let Some(id) = self.video.iter().find(|v| *b > v.start + 0.35 && *b < v.start + v.dur - 0.35).map(|v| v.id) {
                    self.split(id, crate::editor::snap(*b))?;
                    n += 1;
                }
            }
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{AudioItem, Look};

    fn doc() -> Doc {
        let mut d = Doc::default();
        for _ in 0..2 {
            d.push_video(VideoItem::new("a.mp4".into(), 5.0, 60.0, Look::Cover, true));
        }
        d
    }

    #[test]
    fn volume_keys_follow_the_clip() {
        let mut d = doc();
        let id = d.video[0].id;
        d.volume_key(id, 1.0, "add", Some(0.0)).unwrap();
        d.volume_key(id, 3.0, "add", Some(-20.0)).unwrap();
        assert!((d.video[0].fx.sound.level(2.0) + 10.0).abs() < 1e-9);
        assert_eq!((d.video[0].fx.sound.level(0.0), d.video[0].fx.sound.level(9.0)), (0.0, -20.0));
        let b = d.split(id, 2.0).unwrap();
        let v = d.video.iter().find(|v| v.id == b).unwrap();
        assert!((v.fx.sound.level(0.0) + 10.0).abs() < 1e-9 && (v.fx.sound.level(1.0) + 20.0).abs() < 1e-9);
        // Digabung lagi: bentuknya kembali seperti semula.
        d.join(id).unwrap();
        assert!((d.video[0].fx.sound.level(2.0) + 10.0).abs() < 1e-6 && (d.video[0].fx.sound.level(3.0) + 20.0).abs() < 1e-6);
        d.trim_one(id, true, 1.0).unwrap();
        assert!((d.video[0].fx.sound.level(1.0) + 10.0).abs() < 1e-6);
        assert!(d.volume_key(id, 30.0, "add", None).is_err() && d.volume_key(id, 0.5, "delete", None).is_err());
        d.volume_key(id, 0.0, "clear", None).unwrap();
        assert!(d.video[0].fx.is_default());
    }

    #[test]
    fn cuts_land_on_beats() {
        let beats: Vec<f64> = (1..20).map(|i| i as f64 * 0.8).collect();
        let mut d = doc();
        d.audio.push(AudioItem { id: 90, ..AudioItem::new("m.mp3".into(), 0.0, 16.0) });
        assert_eq!(d.clone().beat_cut(&beats, 1, true).unwrap(), 2);
        let mut f = d.clone();
        f.beat_cut(&beats, 1, true).unwrap();
        for v in &f.video {
            let e = v.start + v.dur;
            assert!(beats.iter().any(|b| (b - e).abs() < 0.02), "{e}");
        }
        assert!(d.beat_cut(&beats, 4, false).unwrap() >= 3);
        assert!((d.video_end() - 10.0).abs() < 1e-6);
    }

    #[test]
    fn unknown_values_are_refused_and_limits_hold() {
        assert!(Sound { character: "hantu".into(), ..Default::default() }.checked().is_err());
        assert!(Sound { stem: "drum".into(), ..Default::default() }.checked().is_err());
        assert!(Sound { curve: vec![[f64::NAN, 0.0]], ..Default::default() }.checked().is_err());
        let s = Sound { pan: 9.0, pitch: -99.0, lufs: -90.0, ..Default::default() }.checked().unwrap();
        assert_eq!((s.pan, s.pitch, s.lufs), (1.0, -12.0, -40.0));
        assert_eq!(Sound::default().filters(), (vec![], vec![]));
    }
}
