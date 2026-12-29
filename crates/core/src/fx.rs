//! Efek klip, warna, suara, transisi, bentuk, dan alat analisis. Klip berefek dipanggang dulu menjadi
//! berkas antara (cache), jadi pratinjau, FilmCraft, dan FFmpeg memakai gambar yang sama.

use crate::config::Settings;
use crate::editor::{Doc, Look, VideoItem, snap};
use crate::render::{self, FPS};
use crate::{media, proc};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fx {
    pub speed: f64,
    pub reverse: bool,
    pub fade_in: f64,
    pub fade_out: f64,
    /// Bagian yang dibuang dari kiri, atas, kanan, bawah (0–0,9).
    pub crop: [f64; 4],
    pub flip_h: bool,
    pub flip_v: bool,
    pub rotate: u32,
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub temperature: f64,
    pub hue: f64,
    pub sharpen: f64,
    pub blur: f64,
    pub grain: f64,
    pub vignette: f64,
    pub auto_color: bool,
    pub look: String,
    pub lut: String,
    pub effect: String,
    pub motion: String,
    pub stabilize: bool,
    pub denoise: bool,
    pub voice: bool,
    pub eq: String,
}

impl Default for Fx {
    fn default() -> Self {
        Fx {
            speed: 1.0, reverse: false, fade_in: 0.0, fade_out: 0.0, crop: [0.0; 4], flip_h: false, flip_v: false, rotate: 0, brightness: 0.0,
            contrast: 0.0, saturation: 0.0, temperature: 0.0, hue: 0.0, sharpen: 0.0, blur: 0.0, grain: 0.0, vignette: 0.0, auto_color: false,
            look: String::new(), lut: String::new(), effect: String::new(), motion: String::new(), stabilize: false, denoise: false, voice: false,
            eq: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioFx {
    pub fade_in: f64,
    pub fade_out: f64,
    pub denoise: bool,
    pub voice: bool,
    pub eq: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: String,
    pub dur: f64,
}

/// (id, nama, filter)
pub const LOOKS: &[(&str, &str, &str)] = &[
    ("tajam", "Tajam", "eq=contrast=1.12:saturation=1.1,unsharp=5:5:0.6"),
    ("hangat", "Hangat", "colorbalance=rs=.06:gs=.01:bs=-.06:rm=.06:bm=-.05:rh=.04:bh=-.04"),
    ("dingin", "Dingin", "colorbalance=rs=-.05:bs=.07:rm=-.04:bm=.06:rh=-.03:bh=.04"),
    ("mono", "Hitam putih", "hue=s=0,eq=contrast=1.1"),
    ("sinema", "Sinema", "colorbalance=rs=-.08:gs=.0:bs=.09:rh=.08:gh=.02:bh=-.08,eq=contrast=1.08:saturation=1.05"),
    ("vintage", "Vintage", "curves=preset=vintage,eq=saturation=.85"),
    ("pudar", "Pudar", "curves=all='0/0.1 0.5/0.52 1/0.93',eq=saturation=.85"),
    ("cerah", "Cerah", "eq=saturation=1.45:contrast=1.06:brightness=.02"),
    ("sepia", "Sepia", "colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131"),
];

pub const EFFECTS: &[(&str, &str, &str)] = &[
    ("piksel", "Piksel", "pixelize=w=24:h=24"),
    ("glitch", "Glitch", "rgbashift=rh=8:bh=-8:gv=3,noise=alls=14:allf=t"),
    ("vhs", "VHS", "rgbashift=rh=4:bh=-4,noise=alls=22:allf=t,eq=saturation=.75:contrast=.95,gblur=sigma=.8"),
    ("cermin", "Cermin", "split[ma][mb];[mb]crop=iw/2:ih:0:0,hflip[mc];[ma][mc]overlay=W/2:0"),
    ("negatif", "Negatif", "negate"),
    ("sketsa", "Sketsa", "edgedetect=mode=colormix:high=0.1:low=0.05"),
    ("film", "Film lama", "hue=s=.25,noise=alls=28:allf=t,vignette=PI/4,curves=preset=vintage"),
    ("mimpi", "Mimpi", "split[da][db];[db]gblur=sigma=18[dc];[da][dc]blend=all_mode=screen:all_opacity=.45"),
];

pub const MOTIONS: &[(&str, &str)] =
    &[("masuk", "Mendekat"), ("keluar", "Menjauh"), ("kiri", "Geser ke kiri"), ("kanan", "Geser ke kanan"), ("naik", "Geser ke atas"), ("turun", "Geser ke bawah")];

pub const EQS: &[(&str, &str, &str)] = &[
    ("vokal", "Suara jelas", "highpass=f=90,equalizer=f=250:t=q:w=1:g=-3,equalizer=f=3500:t=q:w=1:g=4"),
    ("bass", "Bass tebal", "bass=g=7:f=110"),
    ("terang", "Terang", "treble=g=5:f=6000"),
    ("telepon", "Telepon", "highpass=f=400,lowpass=f=3200"),
    ("radio", "Radio", "highpass=f=200,lowpass=f=5000,acompressor=ratio=6:threshold=0.08:makeup=2"),
];

pub const TRANSITIONS: &[(&str, &str)] = &[
    ("fade", "Larut"), ("fadeblack", "Lewat hitam"), ("fadewhite", "Lewat putih"), ("slideleft", "Dorong kiri"), ("slideright", "Dorong kanan"),
    ("slideup", "Dorong atas"), ("slidedown", "Dorong bawah"), ("wipeleft", "Sapu kiri"), ("wiperight", "Sapu kanan"), ("wipeup", "Sapu atas"),
    ("wipedown", "Sapu bawah"), ("coverleft", "Tutup kiri"), ("coverright", "Tutup kanan"), ("revealleft", "Buka kiri"), ("revealright", "Buka kanan"),
    ("circleopen", "Lingkaran buka"), ("circleclose", "Lingkaran tutup"), ("rectcrop", "Kotak"), ("vertopen", "Tirai tegak"), ("horzopen", "Tirai datar"),
    ("zoomin", "Zoom"), ("pixelize", "Piksel"), ("dissolve", "Butiran"), ("hblur", "Kabur cepat"), ("radial", "Jarum jam"), ("diagtl", "Diagonal"),
    ("hlslice", "Irisan"), ("squeezeh", "Jepit"), ("hlwind", "Angin"), ("smoothleft", "Halus kiri"), ("smoothup", "Halus atas"),
];

fn known(id: &str, mut list: impl Iterator<Item = &'static str>, what: &str) -> Result<()> {
    if id.is_empty() || list.any(|x| x == id) { Ok(()) } else { bail!("{what} '{id}' tidak dikenal") }
}

impl Fx {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Bagian suara saja, dipakai ketika suara dipisahkan dari videonya.
    pub fn audio(&self) -> AudioFx {
        AudioFx { fade_in: self.fade_in, fade_out: self.fade_out, denoise: self.denoise, voice: self.voice, eq: self.eq.clone() }
    }

    pub fn checked(mut self) -> Result<Self> {
        self.speed = self.speed.clamp(0.25, 4.0);
        for x in [&mut self.brightness, &mut self.contrast, &mut self.saturation, &mut self.temperature] {
            *x = x.clamp(-1.0, 1.0);
        }
        for x in [&mut self.sharpen, &mut self.blur, &mut self.grain, &mut self.vignette] {
            *x = x.clamp(0.0, 1.0);
        }
        self.hue = self.hue.clamp(-180.0, 180.0);
        self.fade_in = self.fade_in.clamp(0.0, 10.0);
        self.fade_out = self.fade_out.clamp(0.0, 10.0);
        self.crop = self.crop.map(|c| c.clamp(0.0, 0.9));
        if self.crop[0] + self.crop[2] > 0.9 || self.crop[1] + self.crop[3] > 0.9 {
            bail!("potongan gambar terlalu besar");
        }
        if ![0, 90, 180, 270].contains(&self.rotate) {
            bail!("putaran harus 0, 90, 180, atau 270");
        }
        known(&self.look, LOOKS.iter().map(|x| x.0), "tampilan")?;
        known(&self.effect, EFFECTS.iter().map(|x| x.0), "efek")?;
        known(&self.motion, MOTIONS.iter().map(|x| x.0), "gerakan")?;
        known(&self.eq, EQS.iter().map(|x| x.0), "ekualiser")?;
        Ok(self)
    }
}

impl AudioFx {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn checked(mut self) -> Result<Self> {
        self.fade_in = self.fade_in.clamp(0.0, 30.0);
        self.fade_out = self.fade_out.clamp(0.0, 30.0);
        known(&self.eq, EQS.iter().map(|x| x.0), "ekualiser")?;
        Ok(self)
    }

    /// Rantai filter FFmpeg tanpa koma di akhir; `anull` bila kosong.
    pub fn chain(&self, dur: f64) -> String {
        let mut f = vec![];
        if self.denoise {
            f.push("afftdn=nr=14:nf=-32".to_string());
        }
        if self.voice {
            f.push("highpass=f=80,equalizer=f=300:t=q:w=1:g=-2,equalizer=f=3500:t=q:w=1:g=3,acompressor=threshold=0.09:ratio=3:attack=8:release=160:makeup=2".into());
        }
        if let Some(e) = EQS.iter().find(|e| e.0 == self.eq) {
            f.push(e.2.into());
        }
        if self.fade_in > 0.0 {
            f.push(format!("afade=t=in:d={:.3}", self.fade_in.min(dur)));
        }
        if self.fade_out > 0.0 {
            let d = self.fade_out.min(dur);
            f.push(format!("afade=t=out:st={:.3}:d={d:.3}", dur - d));
        }
        if f.is_empty() { "anull".into() } else { f.join(",") }
    }
}

impl Transition {
    pub fn checked(mut self) -> Result<Self> {
        if self.kind.is_empty() {
            bail!("pilih transisi");
        }
        known(&self.kind, TRANSITIONS.iter().map(|x| x.0), "transisi")?;
        self.dur = self.dur.clamp(0.2, 3.0);
        Ok(self)
    }
}

fn atempo(mut s: f64) -> String {
    let mut f = vec![];
    while s < 0.5 {
        f.push("atempo=0.5".to_string());
        s /= 0.5;
    }
    while s > 2.0 {
        f.push("atempo=2".to_string());
        s /= 2.0;
    }
    f.push(format!("atempo={s:.5}"));
    f.join(",")
}

fn even(x: f64) -> u32 {
    ((x / 2.0).round() as u32 * 2).max(2)
}

/// Rantai video sebelum perubahan kecepatan. `iw`,`ih` ukuran sumber, `dur` panjang bagian sumber.
fn video_chain(fx: &Fx, iw: u32, ih: u32, dur: f64) -> String {
    let mut f = vec![];
    let (mut w, mut h) = (iw as f64, ih as f64);
    let c = fx.crop;
    if c.iter().any(|x| *x > 0.0) {
        let (cw, chh) = (even(w * (1.0 - c[0] - c[2])), even(h * (1.0 - c[1] - c[3])));
        f.push(format!("crop={cw}:{chh}:{:.0}:{:.0}", w * c[0], h * c[1]));
        (w, h) = (cw as f64, chh as f64);
    }
    match fx.rotate {
        90 => f.push("transpose=1".into()),
        180 => f.push("hflip,vflip".into()),
        270 => f.push("transpose=2".into()),
        _ => {}
    }
    if fx.rotate % 180 == 90 {
        (w, h) = (h, w);
    }
    if fx.flip_h {
        f.push("hflip".into());
    }
    if fx.flip_v {
        f.push("vflip".into());
    }
    if fx.stabilize {
        // Tepi yang bergoyang disembunyikan dengan memperbesar sedikit.
        f.push(format!("deshake=rx=32:ry=32:edge=mirror,crop=iw*.94:ih*.94,scale={}:{}", even(w), even(h)));
    }
    if !fx.motion.is_empty() {
        let (w, h) = (even(w), even(h));
        let p = format!("min(t/{dur:.4},1)");
        f.push(match fx.motion.as_str() {
            "masuk" | "keluar" => {
                let k = if fx.motion == "masuk" { format!("(1+0.18*{p})") } else { format!("(1.18-0.18*{p})") };
                format!("scale=w='2*trunc({w}*{k}/2)':h='2*trunc({h}*{k}/2)':eval=frame,crop={w}:{h}")
            }
            m => {
                let (x, y) = match m {
                    "kiri" => (format!("(iw-ow)*{p}"), "(ih-oh)/2".into()),
                    "kanan" => (format!("(iw-ow)*(1-{p})"), "(ih-oh)/2".into()),
                    "naik" => ("(iw-ow)/2".into(), format!("(ih-oh)*{p}")),
                    _ => ("(iw-ow)/2".into(), format!("(ih-oh)*(1-{p})")),
                };
                format!("scale={}:{},crop={w}:{h}:x='{x}':y='{y}'", even(w as f64 * 1.18), even(h as f64 * 1.18))
            }
        });
    }
    if fx.auto_color {
        f.push("normalize=smoothing=40:independence=0.3:strength=0.8".into());
    }
    if fx.brightness != 0.0 || fx.contrast != 0.0 || fx.saturation != 0.0 {
        let sat = if fx.saturation > 0.0 { 1.0 + fx.saturation * 1.5 } else { 1.0 + fx.saturation };
        f.push(format!("eq=brightness={:.3}:contrast={:.3}:saturation={sat:.3}", fx.brightness * 0.35, 1.0 + fx.contrast * 0.6));
    }
    if fx.temperature != 0.0 {
        let t = 6500.0 - fx.temperature * if fx.temperature > 0.0 { 3000.0 } else { 5500.0 };
        f.push(format!("colortemperature=temperature={t:.0}"));
    }
    if fx.hue != 0.0 {
        f.push(format!("hue=h={:.1}", fx.hue));
    }
    if let Some(l) = LOOKS.iter().find(|l| l.0 == fx.look) {
        f.push(l.2.into());
    }
    if !fx.lut.is_empty() {
        f.push("lut3d=warna.cube".into());
    }
    if fx.sharpen > 0.0 {
        f.push(format!("unsharp=5:5:{:.2}", fx.sharpen * 1.8));
    }
    if fx.blur > 0.0 {
        f.push(format!("gblur=sigma={:.1}", fx.blur * 30.0));
    }
    if let Some(e) = EFFECTS.iter().find(|e| e.0 == fx.effect) {
        f.push(e.2.into());
    }
    if fx.grain > 0.0 {
        f.push(format!("noise=alls={:.0}:allf=t", fx.grain * 40.0));
    }
    if fx.vignette > 0.0 {
        f.push(format!("vignette=angle={:.3}", 0.35 + fx.vignette * 0.75));
    }
    f.push(format!("scale={}:{},setsar=1,format=yuv420p", even(w), even(h)));
    f.join(",")
}

fn stamp(p: &str) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

fn cache(settings: &Settings, key: &impl Serialize, src: &str, ext: &str) -> Result<PathBuf> {
    let raw = format!("v1|{}|{}", serde_json::to_string(key)?, stamp(src));
    let h: String = Sha256::digest(raw.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    let dir = settings.work_dir.join("olah");
    std::fs::create_dir_all(&dir)?;
    Ok(std::path::absolute(dir.join(format!("{h}.{ext}")))?)
}

/// Lokasi hasil olahan bila klip ini memang perlu diolah.
pub fn baked_path(settings: &Settings, v: &VideoItem) -> Option<PathBuf> {
    if v.src.is_empty() || v.fx.is_default() {
        return None;
    }
    cache(settings, &(&v.src, v.inp, v.dur, &v.fx, v.has_audio), &v.src, "mp4").ok()
}

const VENC: &[&str] = &["-c:v", "libx264", "-preset", "veryfast", "-crf", "17", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"];

/// Olah satu klip: hasilnya tepat sepanjang `v.dur` dan sudah berisi semua efeknya.
pub async fn bake(settings: &Settings, v: &VideoItem) -> Result<PathBuf> {
    let out = baked_path(settings, v).context("klip tidak punya efek")?;
    if out.exists() {
        return Ok(out);
    }
    let info = render::probe(settings, Path::new(&v.src)).await?;
    let tmp = tempdir(settings)?;
    if !v.fx.lut.is_empty() {
        std::fs::copy(&v.fx.lut, tmp.0.join("warna.cube")).context("berkas LUT tidak bisa dibaca")?;
    }
    let span = v.span();
    let mut src = PathBuf::from(&v.src);
    let mut inp = v.inp;
    if v.fx.reverse {
        // `reverse` menahan semua frame di memori, jadi dikerjakan per dua detik.
        let n = (span / 2.0).ceil().max(1.0) as usize;
        let mut list = String::new();
        for i in (0..n).rev() {
            let (a, d) = (i as f64 * 2.0, (span - i as f64 * 2.0).min(2.0));
            let mut c = proc::cmd(&settings.ffmpeg_path);
            c.current_dir(&tmp.0).args(["-v", "error", "-y", "-ss", &format!("{:.4}", v.inp + a), "-t", &format!("{d:.4}"), "-i"]).arg(&v.src);
            c.args(["-vf", &format!("fps={FPS},reverse,setpts=PTS-STARTPTS")]);
            if v.has_audio {
                c.args(["-af", "areverse"]);
            }
            c.args(VENC).args(["-f", "mpegts", &format!("b{i}.ts")]);
            proc::run(c, Duration::from_secs(600), "putar mundur").await?;
            list += &format!("file 'b{i}.ts'\n");
        }
        std::fs::write(tmp.0.join("b.txt"), list)?;
        let mut c = proc::cmd(&settings.ffmpeg_path);
        c.current_dir(&tmp.0).args(["-v", "error", "-y", "-f", "concat", "-i", "b.txt", "-c", "copy", "-bsf:a", "aac_adtstoasc", "mundur.mp4"]);
        proc::run(c, Duration::from_secs(300), "gabung mundur").await?;
        src = tmp.0.join("mundur.mp4");
        inp = 0.0;
    }
    let mut vf = format!("fps={FPS},setpts=PTS-STARTPTS,{}", video_chain(&v.fx, info.width, info.height, span));
    vf += &format!(",setpts=PTS/{:.6},fps={FPS},tpad=stop_mode=clone:stop_duration=1,trim=0:{:.4}", v.fx.speed, v.dur);
    if v.fx.fade_in > 0.0 {
        vf += &format!(",fade=t=in:d={:.3}", v.fx.fade_in.min(v.dur));
    }
    if v.fx.fade_out > 0.0 {
        let d = v.fx.fade_out.min(v.dur);
        vf += &format!(",fade=t=out:st={:.3}:d={d:.3}", v.dur - d);
    }
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.current_dir(&tmp.0).args(["-v", "error", "-y", "-ss", &format!("{inp:.4}"), "-t", &format!("{span:.4}"), "-i"]).arg(std::path::absolute(&src)?);
    let mut fc = format!("[0:v]{vf}[v]");
    if v.has_audio {
        fc += &format!(";[0:a]aresample=48000,{},{},apad,atrim=0:{:.4}[a]", atempo(v.fx.speed), v.fx.audio().chain(v.dur), v.dur);
    }
    c.args(["-filter_complex", &fc, "-map", "[v]"]);
    if v.has_audio {
        c.args(["-map", "[a]"]);
    }
    // Keyframe rapat supaya pratinjau bisa melompat dengan cepat.
    c.args(VENC).args(["-g", "15", "-movflags", "+faststart", "hasil.mp4"]);
    proc::run(c, Duration::from_secs(3600), "olah klip").await?;
    std::fs::rename(tmp.0.join("hasil.mp4"), &out)?;
    Ok(out)
}

async fn bake_audio(settings: &Settings, src: &str, inp: f64, dur: f64, fx: &AudioFx) -> Result<PathBuf> {
    let out = cache(settings, &(src, inp, dur, fx), src, "m4a")?;
    if !out.exists() {
        let tmp = out.with_extension("tmp.m4a");
        let mut c = proc::cmd(&settings.ffmpeg_path);
        c.args(["-v", "error", "-y", "-ss", &format!("{inp:.4}"), "-t", &format!("{dur:.4}"), "-i", src, "-vn", "-af", &fx.chain(dur)]);
        c.args(["-c:a", "aac", "-b:a", "256k", "-ar", "48000", "-ac", "2"]).arg(&tmp);
        proc::run(c, Duration::from_secs(900), "olah suara").await?;
        std::fs::rename(tmp, &out)?;
    }
    Ok(out)
}

struct Tmp(PathBuf);
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tempdir(settings: &Settings) -> Result<Tmp> {
    let d = std::path::absolute(settings.work_dir.join("olah").join(format!("tmp-{}", uuid::Uuid::new_v4())))?;
    std::fs::create_dir_all(&d)?;
    Ok(Tmp(d))
}

/// Ganti klip berefek dengan hasil olahannya dan transisi dengan klip gabungan, tanpa mengubah durasi.
pub async fn flatten(settings: &Settings, doc: &Doc) -> Result<Doc> {
    let mut d = doc.clone();
    for v in &mut d.video {
        if !v.fx.is_default() && !v.src.is_empty() {
            v.src = bake(settings, v).await?.to_string_lossy().into_owned();
            (v.inp, v.src_dur, v.fx) = (0.0, v.dur, Fx::default());
        }
    }
    for a in &mut d.audio {
        if !a.fx.is_default() {
            a.src = bake_audio(settings, &a.src, a.inp, a.dur, &a.fx).await?.to_string_lossy().into_owned();
            (a.inp, a.src_dur, a.fx) = (0.0, a.dur, AudioFx::default());
        }
    }
    let mut i = 0;
    while i + 1 < d.video.len() {
        let Some(t) = d.video[i].transition.take() else {
            i += 1;
            continue;
        };
        let half = (snap(t.dur / 2.0)).min(snap(d.video[i].dur * 0.4)).min(snap(d.video[i + 1].dur * 0.4));
        if half < 2.0 / FPS as f64 {
            i += 1;
            continue;
        }
        let a = VideoItem { inp: d.video[i].inp + d.video[i].dur - half, dur: half, push_in: false, ..d.video[i].clone() };
        let b = VideoItem { dur: half, transition: None, push_in: false, ..d.video[i + 1].clone() };
        let src = join(settings, &a, &b, &t.kind, half, (d.w, d.h)).await?;
        d.video[i].dur -= half;
        let next = &mut d.video[i + 1];
        next.dur -= half;
        next.inp += half;
        next.push_in = false;
        let mid = VideoItem { start: a.start + d.video[i].dur, ..VideoItem::new(src.to_string_lossy().into_owned(), half * 2.0, half * 2.0, Look::Cover, true) };
        d.video.insert(i + 1, mid);
        i += 2;
    }
    let mut at = 0.0;
    for v in &mut d.video {
        v.start = at;
        at = snap(at + v.dur);
    }
    Ok(d)
}

/// Gabungkan ekor A dan kepala B; sisi yang kehabisan gambar menahan frame terakhir atau pertamanya.
async fn join(settings: &Settings, a: &VideoItem, b: &VideoItem, kind: &str, half: f64, size: (u32, u32)) -> Result<PathBuf> {
    let out = cache(settings, &(a, b, kind, half, size), &a.src, "mp4")?;
    if out.exists() {
        return Ok(out);
    }
    let d = half * 2.0;
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y"]);
    let (mut fc, mut n) = (String::new(), 0);
    for (l, v) in [("a", a), ("b", b)] {
        let pad = if l == "a" { "stop" } else { "start" };
        if v.src.is_empty() {
            fc += &format!("color=black:s={}x{}:r={FPS}:d={d:.4},setsar=1,format=yuv420p,settb=AVTB[{l}];", size.0, size.1);
        } else {
            c.args(["-ss", &format!("{:.4}", v.inp), "-t", &format!("{half:.4}"), "-i", &v.src]);
            fc += &render::compose_chain(settings, v, n, half, size, &format!("{l}0")).await?;
            fc += &format!("[{l}0]tpad={pad}_mode=clone:{pad}_duration={half:.4},trim=0:{d:.4},setpts=PTS-STARTPTS,settb=AVTB[{l}];");
        }
        if !v.src.is_empty() && v.has_audio && !v.muted {
            fc += &format!("[{n}:a]aresample=48000,aformat=channel_layouts=stereo,volume={}dB,apad,atrim=0:{half:.4}[{l}s];", v.gain_db);
        } else {
            fc += &format!("anullsrc=r=48000:cl=stereo,atrim=0:{half:.4}[{l}s];");
        }
        n += usize::from(!v.src.is_empty());
    }
    fc += &format!("[a][b]xfade=transition={kind}:duration={d:.4}:offset=0,format=yuv420p[v];[as][bs]concat=n=2:v=0:a=1[s]");
    let tmp = out.with_extension("tmp.mp4");
    c.args(["-filter_complex", &fc, "-map", "[v]", "-map", "[s]", "-t", &format!("{d:.4}")]).args(VENC).arg(&tmp);
    proc::run(c, Duration::from_secs(900), "transisi").await?;
    std::fs::rename(tmp, &out)?;
    Ok(out)
}

// ---------------- media dan analisis ----------------

pub const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/// Jadikan foto sebagai video diam supaya bisa dipakai di trek utama.
pub async fn still_video(settings: &Settings, img: &Path, seconds: f64) -> Result<PathBuf> {
    let src = std::path::absolute(img)?.to_string_lossy().into_owned();
    let out = cache(settings, &(&src, seconds, "diam"), &src, "mp4")?;
    if !out.exists() {
        let tmp = out.with_extension("tmp.mp4");
        let mut c = proc::cmd(&settings.ffmpeg_path);
        c.args(["-v", "error", "-y", "-loop", "1", "-framerate", "30", "-t", &format!("{seconds}"), "-i", &src])
            .args(["-vf", "scale='min(2160,iw)':-2,setsar=1,format=yuv420p", "-c:v", "libx264", "-preset", "veryfast", "-tune", "stillimage", "-crf", "17"])
            .arg(&tmp);
        proc::run(c, Duration::from_secs(600), "siapkan foto").await?;
        std::fs::rename(tmp, &out)?;
    }
    Ok(out)
}

pub async fn frame(settings: &Settings, src: &str, at: f64, out: &Path) -> Result<()> {
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-ss", &format!("{at:.4}"), "-i", src, "-frames:v", "1"]).arg(out);
    proc::run(c, Duration::from_secs(60), "ambil gambar").await?;
    if !out.exists() {
        bail!("gambar tidak bisa diambil di titik ini");
    }
    Ok(())
}

fn numbers_after(log: &str, key: &str) -> Vec<f64> {
    log.split(key).skip(1).filter_map(|x| x.trim_start().split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).next()?.parse().ok()).collect()
}

/// Titik pergantian gambar, dalam detik sumber.
pub async fn scenes(settings: &Settings, src: &str, inp: f64, dur: f64) -> Result<Vec<f64>> {
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-hide_banner", "-nostats", "-ss", &format!("{inp:.3}"), "-t", &format!("{dur:.3}"), "-i", src])
        .args(["-an", "-vf", "scale=320:-2,select='gt(scene,0.32)',showinfo", "-f", "null", "-"]);
    let o = proc::run(c, Duration::from_secs(1800), "cari adegan").await?;
    Ok(numbers_after(&String::from_utf8_lossy(&o.stderr), "pts_time:").into_iter().map(|t| t + inp).collect())
}

/// Rentang hening `(awal, akhir)`, dalam detik sumber.
pub async fn silences(settings: &Settings, src: &str, inp: f64, dur: f64, min: f64) -> Result<Vec<(f64, f64)>> {
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-hide_banner", "-nostats", "-ss", &format!("{inp:.3}"), "-t", &format!("{dur:.3}"), "-i", src])
        .args(["-vn", "-af", &format!("silencedetect=noise=-35dB:d={min:.2}"), "-f", "null", "-"]);
    let o = proc::run(c, Duration::from_secs(1800), "cari jeda").await?;
    let log = String::from_utf8_lossy(&o.stderr);
    let (a, mut b) = (numbers_after(&log, "silence_start:"), numbers_after(&log, "silence_end:"));
    if b.len() < a.len() {
        b.push(dur);
    }
    // Sisakan sedikit napas di kedua sisi supaya potongan tidak terdengar kasar.
    Ok(a.into_iter().zip(b).map(|(a, b)| (a.max(0.0) + inp + 0.12, b + inp - 0.12)).filter(|(a, b)| b - a > 0.15).collect())
}

/// Waktu ketukan musik dari lonjakan energi suara, dalam detik sumber.
pub async fn beats(settings: &Settings, src: &str, inp: f64, dur: f64) -> Result<Vec<f64>> {
    const RATE: usize = 11025;
    const HOP: usize = 256;
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-ss", &format!("{inp:.3}"), "-t", &format!("{:.3}", dur.min(900.0)), "-i", src])
        .args(["-vn", "-af", "lowpass=f=180", "-ac", "1", "-ar", &RATE.to_string(), "-f", "s16le", "-"]);
    let o = proc::run(c, Duration::from_secs(600), "cari ketukan").await?;
    let pcm: Vec<f64> = o.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0).collect();
    let step = HOP as f64 / RATE as f64;
    Ok(onsets(&pcm.chunks(HOP).map(|w| (w.iter().map(|x| x * x).sum::<f64>() / w.len() as f64).sqrt()).collect::<Vec<_>>(), step).into_iter().map(|t| t + inp).collect())
}

fn onsets(env: &[f64], step: f64) -> Vec<f64> {
    let flux: Vec<f64> = env.windows(2).map(|w| (w[1] - w[0]).max(0.0)).collect();
    let r = (0.4 / step) as usize;
    let gap = (0.25 / step) as usize;
    let mut out: Vec<usize> = vec![];
    for i in 1..flux.len().saturating_sub(1) {
        let w = &flux[i.saturating_sub(r)..(i + r).min(flux.len())];
        let mean = w.iter().sum::<f64>() / w.len() as f64;
        let peak = flux[i] > flux[i - 1] && flux[i] >= flux[i + 1];
        if peak && flux[i] > mean * 3.0 && flux[i] > 0.01 && out.last().map(|l| i - l >= gap).unwrap_or(true) {
            out.push(i);
        }
    }
    out.into_iter().map(|i| (i + 1) as f64 * step).collect()
}

pub const WHISPER_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
pub const WHISPER_SHA: &str = "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe";

pub fn whisper_model() -> PathBuf {
    crate::paths::data_dir().join("models").join("ggml-base.bin")
}

/// Ubah ucapan menjadi teks bertimestamp secara lokal, lewat filter whisper FFmpeg atau `whisper-cli`.
pub async fn transcribe(settings: &Settings, src: &str, inp: f64, dur: f64) -> Result<media::Transcript> {
    let model = whisper_model();
    if !model.exists() {
        bail!("pasang dulu Teks otomatis di Pengaturan › Alat");
    }
    let t = tempdir(settings)?;
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.current_dir(&t.0).args(["-v", "error", "-y", "-ss", &format!("{inp:.3}"), "-t", &format!("{dur:.3}"), "-i", src, "-vn", "-ac", "1", "-ar", "16000", "suara.wav"]);
    proc::run(c, Duration::from_secs(600), "siapkan suara").await?;
    let mut c = proc::cmd(&settings.whisper_path);
    c.current_dir(&t.0).arg("-m").arg(&model).args(["-f", "suara.wav", "-l", "auto", "-osrt", "-ojf", "-of", "teks"]);
    if let Err(e) = proc::run(c, Duration::from_secs(3600), "whisper").await {
        // Beberapa versi FFmpeg membawa whisper sendiri.
        std::fs::copy(&model, t.0.join("model.bin"))?;
        let mut c = proc::cmd(&settings.ffmpeg_path);
        c.current_dir(&t.0).args(["-v", "error", "-y", "-i", "suara.wav", "-af", "whisper=model=model.bin:language=auto:queue=10:destination=teks.srt:format=srt", "-f", "null", "-"]);
        proc::run(c, Duration::from_secs(3600), "whisper FFmpeg").await.map_err(|_| e.context("whisper-cli belum terpasang"))?;
    }
    if let Ok(raw) = std::fs::read(t.0.join("teks.json"))
        && let Ok(x) = media::parse_whisper_json(&String::from_utf8_lossy(&raw))
        && !x.words.is_empty()
    {
        return Ok(x.shifted(-inp));
    }
    Ok(media::load_transcript(&t.0.join("teks.srt"))?.shifted(-inp))
}

// ---------------- bentuk ----------------

pub const SHAPES: &[(&str, &str, f64)] = &[
    ("kotak", "Kotak", 1.6), ("bulat", "Kotak membulat", 1.6), ("lingkaran", "Lingkaran", 1.0), ("garis", "Garis", 12.0), ("panah", "Panah", 2.4),
    ("segitiga", "Segitiga", 1.15), ("bintang", "Bintang", 1.0), ("hati", "Hati", 1.1), ("balon", "Balon kata", 1.4), ("bingkai", "Bingkai", 1.6),
];

pub fn rgb(c: &str) -> (u8, u8, u8) {
    let h = |i: usize| c.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(255);
    (h(1), h(3), h(5))
}

/// Gambar bentuk sebagai PNG transparan selebar 800 piksel.
pub fn shape_png(settings: &Settings, shape: &str, color: &str) -> Result<(PathBuf, f64)> {
    use tiny_skia::*;
    let aspect = SHAPES.iter().find(|s| s.0 == shape).context("bentuk tidak dikenal")?.2;
    let out = cache(settings, &(shape, color), "", "png")?;
    if out.exists() {
        return Ok((out, aspect));
    }
    let (w, h) = (800.0f32, (800.0 / aspect).round() as f32);
    let mut pm = Pixmap::new(w as u32, h as u32).context("ukuran bentuk")?;
    let (r, g, b) = rgb(color);
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color_rgba8(r, g, b, 255);
    let mut p = PathBuilder::new();
    let round = |p: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32| {
        p.move_to(x + r, y);
        p.line_to(x + w - r, y);
        p.quad_to(x + w, y, x + w, y + r);
        p.line_to(x + w, y + h - r);
        p.quad_to(x + w, y + h, x + w - r, y + h);
        p.line_to(x + r, y + h);
        p.quad_to(x, y + h, x, y + h - r);
        p.line_to(x, y + r);
        p.quad_to(x, y, x + r, y);
        p.close();
    };
    let poly = |p: &mut PathBuilder, pts: &[(f32, f32)]| {
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 { p.move_to(x * w, y * h) } else { p.line_to(x * w, y * h) }
        }
        p.close();
    };
    match shape {
        "kotak" | "garis" => poly(&mut p, &[(0., 0.), (1., 0.), (1., 1.), (0., 1.)]),
        "bulat" => round(&mut p, 0., 0., w, h, 70.),
        "bingkai" => round(&mut p, 14., 14., w - 28., h - 28., 50.),
        "lingkaran" => p.push_oval(Rect::from_xywh(0., 0., w, h).unwrap()),
        "segitiga" => poly(&mut p, &[(0.5, 0.), (1., 1.), (0., 1.)]),
        "panah" => poly(&mut p, &[(0., 0.32), (0.62, 0.32), (0.62, 0.), (1., 0.5), (0.62, 1.), (0.62, 0.68), (0., 0.68)]),
        "bintang" => {
            let pts: Vec<(f32, f32)> = (0..10)
                .map(|i| {
                    let (a, r) = (std::f32::consts::PI * (i as f32 / 5.0 - 0.5), if i % 2 == 0 { 0.5 } else { 0.21 });
                    (0.5 + r * a.cos(), 0.5 + r * a.sin())
                })
                .collect();
            poly(&mut p, &pts)
        }
        "hati" => {
            p.move_to(w * 0.5, h);
            p.cubic_to(w * -0.35, h * 0.45, w * 0.15, h * -0.25, w * 0.5, h * 0.22);
            p.cubic_to(w * 0.85, h * -0.25, w * 1.35, h * 0.45, w * 0.5, h);
            p.close();
        }
        _ => {
            round(&mut p, 0., 0., w, h * 0.8, 80.);
            poly(&mut p, &[(0.2, 0.78), (0.42, 0.78), (0.2, 1.)]);
        }
    }
    let path = p.finish().context("bentuk")?;
    if shape == "bingkai" {
        pm.stroke_path(&path, &paint, &Stroke { width: 26.0, ..Default::default() }, Transform::identity(), None);
    } else {
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    pm.save_png(&out)?;
    Ok((out, aspect))
}

/// Topeng hitam putih untuk sudut membulat atau lingkaran.
pub fn mask_png(settings: &Settings, kind: &str, w: u32, h: u32) -> Result<PathBuf> {
    let out = cache(settings, &(kind, w, h, "topeng"), "", "png")?;
    if !out.exists() {
        let (fw, fh) = (w as f64, h as f64);
        let r = if kind == "circle" { fw.min(fh) / 2.0 } else { fw.min(fh) * 0.12 };
        // Lingkaran memakai kotak tengah, jadi gambar yang tidak persegi tetap bulat sempurna.
        let (hx, hy) = if kind == "circle" { (r, r) } else { (fw / 2.0, fh / 2.0) };
        let img = image::GrayImage::from_fn(w, h, |x, y| {
            let (dx, dy) = ((x as f64 + 0.5 - fw / 2.0).abs() - hx + r, (y as f64 + 0.5 - fh / 2.0).abs() - hy + r);
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
            image::Luma([((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8])
        });
        img.save(&out)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_values() {
        assert!(Fx { look: "x".into(), ..Default::default() }.checked().is_err());
        assert_eq!(Fx { speed: 99.0, ..Default::default() }.checked().unwrap().speed, 4.0);
        assert!(Transition { kind: "custom".into(), dur: 1.0 }.checked().is_err());
        assert_eq!(atempo(4.0), "atempo=2,atempo=2.00000");
        assert_eq!(numbers_after("silence_start: -0.02\nx silence_start: 4.5 |", "silence_start:"), [-0.02, 4.5]);
    }

    #[test]
    fn finds_regular_beats() {
        let step = 256.0 / 11025.0;
        let env: Vec<f64> = (0..400).map(|i| { let t = i as f64 * step % 0.5; if t < 0.05 { 0.6 } else { 0.6 * (-t * 12.0).exp() } }).collect();
        let b = onsets(&env, step);
        assert!(b.len() >= 15, "{b:?}");
        assert!(b.windows(2).all(|w| (w[1] - w[0] - 0.5).abs() < 0.06), "{b:?}");
    }

    #[test]
    fn draws_shapes_and_masks() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings { work_dir: d.path().into(), ..Default::default() };
        for (id, _, _) in SHAPES {
            let (p, _) = shape_png(&s, id, "#ff0000").unwrap();
            assert!(image::open(p).unwrap().to_rgba8().pixels().any(|p| p.0 == [255, 0, 0, 255]), "{id}");
        }
        let m = image::open(mask_png(&s, "circle", 100, 60).unwrap()).unwrap().to_luma8();
        assert_eq!((m.get_pixel(50, 30)[0], m.get_pixel(5, 30)[0], m.get_pixel(50, 1)[0] > 100), (255, 0, true));
    }
}
