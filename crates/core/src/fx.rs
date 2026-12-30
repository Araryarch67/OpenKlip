//! Efek klip, warna, suara, transisi, bentuk, dan alat analisis. Klip berefek dipanggang dulu menjadi
//! berkas antara (cache), jadi pratinjau, FilmCraft, dan FFmpeg memakai gambar yang sama.

use crate::config::Settings;
use crate::editor::{Doc, Look, VideoItem, snap};
use crate::render::{self, FPS};
use crate::grade::Grade;
use crate::sound::Sound;
use crate::{media, proc};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fx {
    /// Kecepatan rata-rata; `ramp` membagi cepat-lambatnya di dalam klip.
    pub speed: f64,
    /// Speed ramp: [letak 0–1, kecepatan relatif], lurus di antaranya. Kosong = rata.
    pub ramp: Vec<[f64; 2]>,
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
    /// Kekuatan `effect`, 0–1.
    pub effect_amount: f64,
    pub glow: f64,
    pub rgb: f64,
    pub shake: f64,
    pub zoom_blur: f64,
    pub motion_blur: f64,
    pub motion: String,
    pub stabilize: bool,
    pub denoise: bool,
    pub voice: bool,
    pub eq: String,
    #[serde(flatten)]
    pub sound: Sound,
    #[serde(skip_serializing_if = "Grade::is_default")]
    pub grade: Grade,
}

impl Default for Fx {
    fn default() -> Self {
        Fx {
            speed: 1.0, ramp: vec![], reverse: false, fade_in: 0.0, fade_out: 0.0, crop: [0.0; 4], flip_h: false, flip_v: false, rotate: 0, brightness: 0.0,
            contrast: 0.0, saturation: 0.0, temperature: 0.0, hue: 0.0, sharpen: 0.0, blur: 0.0, grain: 0.0, vignette: 0.0, auto_color: false,
            look: String::new(), lut: String::new(), effect: String::new(), effect_amount: 1.0, glow: 0.0, rgb: 0.0, shake: 0.0, zoom_blur: 0.0, motion_blur: 0.0, motion: String::new(), stabilize: false, denoise: false, voice: false,
            eq: String::new(), sound: Sound::default(), grade: Grade::default(),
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
    #[serde(flatten)]
    pub sound: Sound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: String,
    pub dur: f64,
}

/// (id, nama, filter)
pub const LOOKS: &[(&str, &str, &str)] = &[
    ("tajam", "Crisp", "eq=contrast=1.12:saturation=1.1,unsharp=5:5:0.6"),
    ("hangat", "Warm", "colorbalance=rs=.06:gs=.01:bs=-.06:rm=.06:bm=-.05:rh=.04:bh=-.04"),
    ("dingin", "Cool", "colorbalance=rs=-.05:bs=.07:rm=-.04:bm=.06:rh=-.03:bh=.04"),
    ("mono", "B&W", "hue=s=0,eq=contrast=1.1"),
    ("sinema", "Cinematic", "colorbalance=rs=-.08:gs=.0:bs=.09:rh=.08:gh=.02:bh=-.08,eq=contrast=1.08:saturation=1.05"),
    ("vintage", "Vintage", "curves=preset=vintage,eq=saturation=.85"),
    ("pudar", "Faded", "curves=all='0/0.1 0.5/0.52 1/0.93',eq=saturation=.85"),
    ("cerah", "Vivid", "eq=saturation=1.45:contrast=1.06:brightness=.02"),
    ("sepia", "Sepia", "colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131"),
];

pub const EFFECTS: &[(&str, &str, &str)] = &[
    ("piksel", "Pixelate", "pixelize=w=24:h=24"),
    ("glitch", "Glitch", "rgbashift=rh=8:bh=-8:gv=3,noise=alls=14:allf=t"),
    ("vhs", "VHS", "rgbashift=rh=4:bh=-4,noise=alls=22:allf=t,eq=saturation=.75:contrast=.95,gblur=sigma=.8"),
    ("cermin", "Mirror", "split[ma][mb];[mb]crop=iw/2:ih:0:0,hflip[mc];[ma][mc]overlay=W/2:0"),
    ("negatif", "Negatif", "negate"),
    ("sketsa", "Sketch", "edgedetect=mode=colormix:high=0.1:low=0.05"),
    ("film", "Old film", "hue=s=.25,noise=alls=28:allf=t,vignette=PI/4,curves=preset=vintage"),
    // Cahaya dihitung di gambar kecil lalu diperbesar: hasilnya sama lembutnya dan jauh lebih cepat.
    ("leak", "Light leak", "format=gbrp[la];color=black:s=96x96:r=30:d={d},format=gbrp,geq=r='min(255,300*exp(-(pow(X/W-0.5-0.6*sin(T*0.9),2)+pow(Y/H-0.15,2))/0.10)+190*exp(-(pow(X/W-0.5+0.6*sin(T*0.7),2)+pow(Y/H-0.95,2))/0.08))':g='min(255,130*exp(-(pow(X/W-0.5-0.6*sin(T*0.9),2)+pow(Y/H-0.15,2))/0.07)+30*exp(-(pow(X/W-0.5+0.6*sin(T*0.7),2)+pow(Y/H-0.95,2))/0.06))':b='min(255,40*exp(-(pow(X/W-0.5-0.6*sin(T*0.9),2)+pow(Y/H-0.15,2))/0.04)+110*exp(-(pow(X/W-0.5+0.6*sin(T*0.7),2)+pow(Y/H-0.95,2))/0.08))',scale={w}:{h}:flags=bicubic,setsar=1[lb];[la]setsar=1[lc];[lc][lb]blend=all_mode=screen:shortest=1"),
    ("flare", "Lens flare", "format=gbrp[la];color=black:s=240x240:r=30:d={d},format=gbrp,geq=r='min(255,255*exp(-hypot(X/W-0.3-0.2*sin(T*0.6),Y/H-0.22)/0.045)+150*exp(-pow((Y/H-0.22)/0.012,2)-pow((X/W-0.3-0.2*sin(T*0.6))/0.4,2))+38*lt(hypot(X/W-0.62+0.15*sin(T*0.6),Y/H-0.68),0.06)+26*lt(hypot(X/W-0.7+0.25*sin(T*0.6),Y/H-0.8),0.1))':g='min(255,225*exp(-hypot(X/W-0.3-0.2*sin(T*0.6),Y/H-0.22)/0.04)+170*exp(-pow((Y/H-0.22)/0.012,2)-pow((X/W-0.3-0.2*sin(T*0.6))/0.4,2))+52*lt(hypot(X/W-0.55+0.05*sin(T*0.6),Y/H-0.56),0.035)+20*lt(hypot(X/W-0.7+0.25*sin(T*0.6),Y/H-0.8),0.1))':b='min(255,170*exp(-hypot(X/W-0.3-0.2*sin(T*0.6),Y/H-0.22)/0.035)+230*exp(-pow((Y/H-0.22)/0.012,2)-pow((X/W-0.3-0.2*sin(T*0.6))/0.4,2))+60*lt(hypot(X/W-0.62+0.15*sin(T*0.6),Y/H-0.68),0.06))',scale={w}:{h}:flags=bicubic,setsar=1[lb];[la]setsar=1[lc];[lc][lb]blend=all_mode=screen:shortest=1"),
    ("mimpi", "Dreamy", "split[da][db];[db]gblur=sigma=18[dc];[da][dc]blend=all_mode=screen:all_opacity=.45"),
];

pub const MOTIONS: &[(&str, &str)] =
    &[("masuk", "Zoom in"), ("keluar", "Zoom out"), ("kiri", "Pan kiri"), ("kanan", "Pan kanan"), ("naik", "Pan atas"), ("turun", "Pan bawah")];

pub const EQS: &[(&str, &str, &str)] = &[
    ("vokal", "Vocal", "highpass=f=90,equalizer=f=250:t=q:w=1:g=-3,equalizer=f=3500:t=q:w=1:g=4"),
    ("bass", "Bass boost", "bass=g=7:f=110"),
    ("terang", "Terang", "treble=g=5:f=6000"),
    ("telepon", "Telepon", "highpass=f=400,lowpass=f=3200"),
    ("radio", "Radio", "highpass=f=200,lowpass=f=5000,acompressor=ratio=6:threshold=0.08:makeup=2"),
];

pub const TRANSITIONS: &[(&str, &str)] = &[
    ("fade", "Fade"), ("fadeblack", "Fade ke hitam"), ("fadewhite", "Fade ke putih"), ("slideleft", "Push kiri"), ("slideright", "Push kanan"),
    ("slideup", "Push atas"), ("slidedown", "Push bawah"), ("wipeleft", "Wipe kiri"), ("wiperight", "Wipe kanan"), ("wipeup", "Wipe atas"),
    ("wipedown", "Wipe bawah"), ("coverleft", "Cover kiri"), ("coverright", "Cover kanan"), ("revealleft", "Reveal kiri"), ("revealright", "Reveal kanan"),
    ("circleopen", "Circle open"), ("circleclose", "Circle close"), ("rectcrop", "Box"), ("vertopen", "Split vertikal"), ("horzopen", "Split horizontal"),
    ("zoomin", "Zoom"), ("pixelize", "Pixelate"), ("dissolve", "Dissolve"), ("hblur", "Whip blur"), ("radial", "Clock wipe"), ("diagtl", "Diagonal"),
    ("hlslice", "Slice"), ("squeezeh", "Squeeze"), ("hlwind", "Wind"), ("smoothleft", "Smooth kiri"), ("smoothup", "Smooth atas"),
    ("whip", "Whip pan"), ("whipup", "Whip pan atas"), ("luma", "Luma fade"), ("zoomlewat", "Zoom through"), ("spin", "Spin"), ("kilat", "Flash"), ("lightleak", "Light leak"),
    ("glitch", "Glitch"), ("fokus", "Blur dissolve"), ("hatibuka", "Mask hati"), ("bintangbuka", "Mask bintang"), ("ketupatbuka", "Mask diamond"),
];

fn known(id: &str, mut list: impl Iterator<Item = &'static str>, what: &str) -> Result<()> {
    if id.is_empty() || list.any(|x| x == id) { Ok(()) } else { bail!("{what} '{id}' tidak dikenal") }
}

impl Fx {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Luas di bawah kurva kecepatan dari 0 sampai `u`.
    fn area(&self, u: f64) -> f64 {
        self.ramp.windows(2).map(|w| {
            let ([x0, y0], [x1, y1]) = (w[0], w[1]);
            let e = u.clamp(x0, x1);
            let y = y0 + (y1 - y0) * (e - x0) / (x1 - x0).max(1e-9);
            (y0 + y) / 2.0 * (e - x0)
        }).sum()
    }

    /// Bagian sumber (0–1) yang sudah terpakai pada bagian waktu klip `u` (0–1).
    pub fn warp(&self, u: f64) -> f64 {
        if self.ramp.len() < 2 { u } else { self.area(u) / self.area(1.0).max(1e-9) }
    }

    /// Kebalikan `warp`.
    pub fn unwarp(&self, p: f64) -> f64 {
        if self.ramp.len() < 2 {
            return p;
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..40 {
            let m = (lo + hi) / 2.0;
            if self.warp(m) < p { lo = m } else { hi = m }
        }
        (lo + hi) / 2.0
    }

    /// Belah speed ramp di `u`; tiap sisi memakai sumber dan bentuk kurva yang sama seperti sebelumnya.
    pub fn split_ramp(&self, u: f64) -> (Fx, Fx) {
        let (mut a, mut b) = (self.clone(), self.clone());
        if self.ramp.len() < 2 {
            return (a, b);
        }
        let w = self.ramp.windows(2).find(|w| u <= w[1][0]).unwrap_or(&self.ramp[self.ramp.len() - 2..]);
        let y = w[0][1] + (w[1][1] - w[0][1]) * (u - w[0][0]) / (w[1][0] - w[0][0]).max(1e-9);
        a.ramp = self.ramp.iter().filter(|p| p[0] < u - 0.005).map(|p| [p[0] / u, p[1]]).chain([[1.0, y]]).collect();
        b.ramp = [[0.0, y]].into_iter().chain(self.ramp.iter().filter(|p| p[0] > u + 0.005).map(|p| [(p[0] - u) / (1.0 - u), p[1]])).collect();
        let p = self.warp(u);
        a.speed = self.speed * p / u;
        b.speed = self.speed * (1.0 - p) / (1.0 - u);
        (a, b)
    }

    /// Bagian suara saja, dipakai ketika suara dipisahkan dari videonya.
    pub fn audio(&self) -> AudioFx {
        AudioFx { fade_in: self.fade_in, fade_out: self.fade_out, denoise: self.denoise, voice: self.voice, eq: self.eq.clone(), sound: self.sound.clone() }
    }

    /// Ukuran gambar setelah dipotong dan diputar.
    fn size(&self, w: u32, h: u32) -> (u32, u32) {
        let c = self.crop;
        let (w, h) = if c.iter().any(|x| *x > 0.0) { (even(w as f64 * (1.0 - c[0] - c[2])), even(h as f64 * (1.0 - c[1] - c[3]))) } else { (w, h) };
        let (w, h) = if self.rotate % 180 == 90 { (h, w) } else { (w, h) };
        (even(w as f64), even(h as f64))
    }

    /// Bagian gambar saja. Suara dicampur terpisah, jadi mengubahnya tidak mengolah ulang gambar.
    pub fn picture(&self) -> Fx {
        Fx { denoise: false, voice: false, eq: String::new(), sound: Sound::default(), ..self.clone() }
    }

    pub fn checked(mut self) -> Result<Self> {
        self.speed = self.speed.clamp(0.1, 10.0);
        if !self.ramp.is_empty() {
            self.ramp.iter_mut().for_each(|p| *p = [p[0].clamp(0.0, 1.0), p[1].clamp(0.05, 20.0)]);
            self.ramp.sort_by(|a, b| a[0].total_cmp(&b[0]));
            self.ramp.dedup_by(|a, b| a[0] - b[0] < 0.005);
            if !(2..=16).contains(&self.ramp.len()) || self.ramp.iter().flatten().any(|x| !x.is_finite()) {
                bail!("speed ramp butuh 2 sampai 16 titik");
            }
            let n = self.ramp.len();
            (self.ramp[0][0], self.ramp[n - 1][0]) = (0.0, 1.0);
        }
        for x in [&mut self.brightness, &mut self.contrast, &mut self.saturation, &mut self.temperature] {
            *x = x.clamp(-1.0, 1.0);
        }
        for x in [&mut self.sharpen, &mut self.blur, &mut self.grain, &mut self.vignette, &mut self.effect_amount, &mut self.glow, &mut self.rgb, &mut self.shake, &mut self.zoom_blur, &mut self.motion_blur] {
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
        known(&self.eq, EQS.iter().map(|x| x.0), "equalizer")?;
        self.sound = self.sound.checked()?;
        self.grade = self.grade.checked()?;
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
        known(&self.eq, EQS.iter().map(|x| x.0), "equalizer")?;
        self.sound = self.sound.checked()?;
        Ok(self)
    }

    /// Rantai filter FFmpeg tanpa koma di akhir; `anull` bila kosong.
    pub fn chain(&self, dur: f64) -> String {
        let (mut f, after) = self.sound.filters();
        if self.denoise {
            f.push("afftdn=nr=14:nf=-32".to_string());
        }
        if self.voice {
            f.push("highpass=f=80,equalizer=f=300:t=q:w=1:g=-2,equalizer=f=3500:t=q:w=1:g=3,acompressor=threshold=0.09:ratio=3:attack=8:release=160:makeup=2".into());
        }
        if let Some(e) = EQS.iter().find(|e| e.0 == self.eq) {
            f.push(e.2.into());
        }
        f.extend(after);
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

pub fn atempo(mut s: f64) -> String {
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
    if fx.shake > 0.0 {
        // Beberapa gelombang yang tidak sekelipatan terasa acak, tetapi selalu sama di setiap render.
        let (w, h, k) = (even(w), even(h), 1.0 + 0.12 * fx.shake);
        f.push(format!("scale={}:{},crop={w}:{h}:x='(iw-ow)/2*(1+0.6*sin(t*23.1)+0.4*sin(t*37.7+1.3))':y='(ih-oh)/2*(1+0.6*sin(t*27.3+0.7)+0.4*sin(t*41.9+2.1))'", even(w as f64 * k), even(h as f64 * k)));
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
    if fx.motion_blur > 0.0 {
        f.push(format!("tmix=frames={}", 2 + (fx.motion_blur * 6.0).round() as u32));
    }
    if fx.zoom_blur > 0.0 {
        let (w, h) = (even(w), even(h));
        const N: usize = 7;
        let outs: String = (0..N).map(|i| format!("[zb{i}]")).collect();
        let copies: String = (1..N).map(|i| {
            let k = 1.0 + 0.035 * fx.zoom_blur * i as f64;
            format!("[zb{i}]scale={}:{},crop={w}:{h}[zc{i}];", even(w as f64 * k), even(h as f64 * k))
        }).collect();
        let ins: String = (1..N).map(|i| format!("[zc{i}]")).collect();
        f.push(format!("scale={w}:{h},format=yuv444p,split={N}{outs};{copies}[zb0]{ins}mix=inputs={N}"));
    }
    if fx.rgb > 0.0 {
        let d = (w * 0.018 * fx.rgb).round().max(1.0);
        f.push(format!("rgbashift=rh={d}:bh=-{d}"));
    }
    if fx.glow > 0.0 {
        f.push(format!("format=gbrp,split[ga][gb];[gb]curves=all='0/0 0.45/0 1/1',gblur=sigma={:.1}[gc];[ga][gc]blend=all_mode=screen:all_opacity={:.3}", w / 45.0, fx.glow));
    }
    if let Some(e) = EFFECTS.iter().find(|e| e.0 == fx.effect).filter(|_| fx.effect_amount > 0.0) {
        let e = e.2.replace("{w}", &even(w).to_string()).replace("{h}", &even(h).to_string()).replace("{d}", &format!("{:.3}", dur + 1.0));
        f.push(if fx.effect_amount < 1.0 {
            let size = format!("scale={}:{},setsar=1,format=gbrp", even(w), even(h));
            format!("split[ea][eb];[ea]{size}[ec];[eb]{e},{size}[ed];[ed][ec]blend=all_mode=normal:all_opacity={:.3}", fx.effect_amount)
        } else {
            e
        });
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

pub fn stamp(p: &str) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn cache(settings: &Settings, key: &impl Serialize, src: &str, ext: &str) -> Result<PathBuf> {
    let raw = format!("v1|{}|{}", serde_json::to_string(key)?, stamp(src));
    let h: String = Sha256::digest(raw.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    let dir = settings.work_dir.join("olah");
    std::fs::create_dir_all(&dir)?;
    Ok(std::path::absolute(dir.join(format!("{h}.{ext}")))?)
}

/// Lokasi hasil olahan bila klip ini memang perlu diolah.
pub fn baked_path(settings: &Settings, v: &VideoItem) -> Option<PathBuf> {
    if v.src.is_empty() || v.fx.picture().is_default() {
        return None;
    }
    cache(settings, &(&v.src, v.inp, v.dur, &v.fx.picture(), v.has_audio), &v.src, "mp4").ok()
}

const VENC: &[&str] = &["-c:v", "libx264", "-preset", "veryfast", "-crf", "17", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"];

/// Titik (waktu sumber, waktu klip) yang mengikuti kurva speed ramp; kosong bila kecepatannya rata.
pub fn knots(fx: &Fx, span: f64, dur: f64) -> Vec<(f64, f64)> {
    if fx.ramp.len() < 2 {
        return vec![];
    }
    let n = ((dur / 0.2).round() as usize).clamp(4, 40);
    (0..=n).map(|i| (span * fx.warp(i as f64 / n as f64), dur * i as f64 / n as f64)).collect()
}

/// Filter perubahan kecepatan suara. `tag` membedakan label bila dipakai beberapa kali dalam satu grafik.
pub fn tempo(speed: f64, knots: &[(f64, f64)], tag: &str) -> String {
    if knots.is_empty() {
        return atempo(speed);
    }
    // Suara diolah per ruas; tiap ruas dipaskan supaya tidak bergeser dari gambarnya.
    let n = knots.len() - 1;
    let mut s = format!("asplit={n}{};", (0..n).map(|i| format!("[{tag}a{i}]")).collect::<String>());
    for (i, w) in knots.windows(2).enumerate() {
        let (src, dst) = ((w[1].0 - w[0].0).max(1e-4), w[1].1 - w[0].1);
        s += &format!("[{tag}a{i}]atrim={:.5}:{:.5},asetpts=PTS-STARTPTS,{},apad,atrim=0:{dst:.5},afade=t=in:d=0.004,afade=t=out:st={:.5}:d=0.004[{tag}b{i}];", w[0].0, w[1].0, atempo(src / dst), dst - 0.004);
    }
    s + &format!("{}concat=n={n}:v=0:a=1", (0..n).map(|i| format!("[{tag}b{i}]")).collect::<String>())
}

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
            proc::run(c, Duration::from_secs(600), "reverse").await?;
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
    // Waktu berjalan mengikuti kurva: jumlah ruas lurus dari waktu sumber ke waktu klip.
    let knots = knots(&v.fx, span, v.dur);
    let pts = if knots.is_empty() {
        format!("PTS/{:.6}", v.fx.speed)
    } else {
        let l: Vec<String> = knots.windows(2).map(|w| format!("{:.6}*clip(T-{:.5},0,{:.5})", (w[1].1 - w[0].1) / (w[1].0 - w[0].0).max(1e-6), w[0].0, w[1].0 - w[0].0)).collect();
        format!("'({})/TB'", l.join("+"))
    };
    vf += &format!(",setpts={pts},fps={FPS},tpad=stop_mode=clone:stop_duration=1,trim=0:{:.4}", v.dur);
    if v.fx.fade_in > 0.0 {
        vf += &format!(",fade=t=in:d={:.3}", v.fx.fade_in.min(v.dur));
    }
    if v.fx.fade_out > 0.0 {
        let d = v.fx.fade_out.min(v.dur);
        vf += &format!(",fade=t=out:st={:.3}:d={d:.3}", v.dur - d);
    }
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.current_dir(&tmp.0).args(["-v", "error", "-y", "-ss", &format!("{inp:.4}"), "-t", &format!("{span:.4}"), "-i"]).arg(std::path::absolute(&src)?);
    let mut fc = if v.fx.grade.is_default() {
        format!("[0:v]{vf}[v]")
    } else {
        // Paling akhir, sama seperti shader pratinjau yang mewarnai hasil olahan.
        let g = v.fx.grade.chain(settings, &tmp.0, "wr", v.fx.size(info.width, info.height), None, None, "polos", "v")?;
        format!("[0:v]{vf}[polos];{}", g.trim_end_matches(';'))
    };
    if v.has_audio {
        let tempo = tempo(v.fx.speed, &knots, "r");
        fc += &format!(";[0:a]aresample=48000,{tempo},{},apad,atrim=0:{:.4}[a]", v.fx.picture().audio().chain(v.dur), v.dur);
    }
    std::fs::write(tmp.0.join("filter.txt"), &fc)?;
    let flag = proc::filter_file(&settings.ffmpeg_path).await;
    c.args([flag, "filter.txt", "-map", "[v]"]);
    if v.has_audio {
        c.args(["-map", "[a]"]);
    }
    // Keyframe rapat supaya pratinjau bisa melompat dengan cepat.
    c.args(VENC).args(["-g", "15", "-movflags", "+faststart", "hasil.mp4"]);
    proc::run(c, Duration::from_secs(3600), "olah klip").await?;
    std::fs::rename(tmp.0.join("hasil.mp4"), &out)?;
    Ok(out)
}

pub struct Tmp(PathBuf);

impl Tmp {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn tempdir(settings: &Settings) -> Result<Tmp> {
    let d = std::path::absolute(settings.work_dir.join("olah").join(format!("tmp-{}", uuid::Uuid::new_v4())))?;
    std::fs::create_dir_all(&d)?;
    Ok(Tmp(d))
}

/// Ganti klip berefek dengan hasil olahannya dan transisi dengan klip gabungan, tanpa mengubah durasi.
pub async fn flatten(settings: &Settings, doc: &Doc) -> Result<Doc> {
    let mut d = doc.clone();
    // Separuh panjang tiap transisi, dan sisa gambar di luar potongan yang bisa ikut bergerak selama transisi.
    let halves: Vec<f64> = d.video.iter().enumerate().map(|(i, v)| match (&v.transition, d.video.get(i + 1)) {
        (Some(t), Some(n)) => Some(snap(t.dur / 2.0).min(snap(v.dur * 0.4)).min(snap(n.dur * 0.4))).filter(|h| *h >= 2.0 / FPS as f64).unwrap_or(0.0),
        _ => 0.0,
    }).collect();
    let mut spare = vec![];
    for (i, v) in d.video.iter_mut().enumerate() {
        let (pre, post) = handles(v, if i > 0 { halves[i - 1] } else { 0.0 }, halves[i]);
        spare.push((pre, post));
        let dur = v.dur;
        v.inp -= pre * v.fx.speed;
        v.dur += pre + post;
        crate::motion::shift(&mut v.keys, pre);
        if !v.fx.picture().is_default() && !v.src.is_empty() {
            v.src = bake(settings, v).await?.to_string_lossy().into_owned();
            (v.inp, v.src_dur, v.fx) = (0.0, v.dur, Fx::default());
        }
        if crate::motion::moves(v) {
            v.src = crate::motion::bake(settings, v, (d.w, d.h)).await?.to_string_lossy().into_owned();
            (v.inp, v.src_dur, v.look, v.zoom, v.push_in) = (0.0, v.dur, Look::Cover, 1.0, false);
            (v.pose, v.keys, v.cut, v.anims) = (Default::default(), vec![], None, Default::default());
        }
        (v.inp, v.dur) = (v.inp + pre, dur);
    }
    let (mut i, mut n) = (0, 0);
    while i + 1 < d.video.len() {
        let half = halves[n];
        n += 1;
        let Some(t) = d.video[i].transition.take() else {
            i += 1;
            continue;
        };
        if half <= 0.0 {
            i += 1;
            continue;
        }
        let a = VideoItem { inp: d.video[i].inp + d.video[i].dur - half, dur: half + spare[n - 1].1, push_in: false, ..d.video[i].clone() };
        let b = VideoItem { inp: d.video[i + 1].inp - spare[n].0, dur: half + spare[n].0, transition: None, push_in: false, ..d.video[i + 1].clone() };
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

/// Bagian sumber sebelum dan sesudah potongan yang boleh ikut diputar selama transisi, dalam detik timeline.
fn handles(v: &VideoItem, pre: f64, post: f64) -> (f64, f64) {
    let f = &v.fx;
    // Efek yang terikat pada awal atau akhir klip akan bergeser, jadi klip seperti itu memakai frame diam.
    if v.src.is_empty() || v.push_in || v.anims.active() || f.reverse || f.stabilize || !f.ramp.is_empty() || !f.motion.is_empty() || f.fade_in > 0.0 || f.fade_out > 0.0 {
        return (0.0, 0.0);
    }
    let fit = |want: f64, room: f64| (want.min(room / f.speed) * FPS as f64 + 1e-6).floor().max(0.0) / FPS as f64;
    (fit(pre, v.inp), fit(post, v.src_dur - v.inp - v.span() - 0.1))
}

/// Gabungkan ekor A dan kepala B; sisi yang kehabisan gambar menahan frame terakhir atau pertamanya.
async fn join(settings: &Settings, a: &VideoItem, b: &VideoItem, kind: &str, half: f64, size: (u32, u32)) -> Result<PathBuf> {
    let out = cache(settings, &(a, b, kind, half, size, "gerak"), &a.src, "mp4")?;
    if out.exists() {
        return Ok(out);
    }
    let d = half * 2.0;
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y"]);
    let (mut fc, mut n) = (String::new(), 0);
    for (l, v) in [("a", a), ("b", b)] {
        let pad = if l == "a" { "stop" } else { "start" };
        // Suara berganti tepat di tengah dengan saling melebur sebentar, supaya tidak terdengar bunyi potongan.
        let sound = if l == "a" { format!("afade=t=out:st={half:.4}:d=0.16,apad") } else { format!("afade=t=in:st={:.4}:d=0.16,adelay={1}|{1},apad", (v.dur - half - 0.16).max(0.0), ((d - v.dur) * 1000.0).round()) };
        if v.src.is_empty() {
            fc += &format!("color=black:s={}x{}:r={FPS}:d={d:.4},setsar=1,format=yuv420p,settb=AVTB[{l}];", size.0, size.1);
        } else {
            c.args(["-ss", &format!("{:.4}", v.inp), "-t", &format!("{:.4}", v.dur), "-i", &v.src]);
            fc += &render::compose_chain(settings, v, n, v.dur, size, &format!("{l}0")).await?;
            fc += &format!("[{l}0]tpad={pad}_mode=clone:{pad}_duration={half:.4},trim=0:{d:.4},setpts=PTS-STARTPTS,settb=AVTB[{l}];");
        }
        if !v.src.is_empty() && v.has_audio && !v.muted {
            fc += &format!("[{n}:a]aresample=48000,aformat=channel_layouts=stereo,volume={}dB,{sound},atrim=0:{d:.4}[{l}s];", v.gain_db);
        } else {
            fc += &format!("anullsrc=r=48000:cl=stereo,atrim=0:{d:.4}[{l}s];");
        }
        n += usize::from(!v.src.is_empty());
    }
    fc += &format!("{},format=yuv420p[v];[as][bs]amerge=inputs=2,pan=stereo|c0=c0+c2|c1=c1+c3[s]", mix_chain(kind, d, size));
    let tmp = out.with_extension("tmp.mp4");
    c.args(["-filter_complex", &fc, "-map", "[v]", "-map", "[s]", "-t", &format!("{d:.4}")]).args(VENC).arg(&tmp);
    proc::run(c, Duration::from_secs(900), "transisi").await?;
    std::fs::rename(tmp, &out)?;
    Ok(out)
}

/// Filter yang mempertemukan `[a]` dan `[b]` selama `d` detik.
fn mix_chain(kind: &str, d: f64, (w, h): (u32, u32)) -> String {
    let own = |e: String| format!("[a]format=yuv444p[a4];[b]format=yuv444p[b4];[a4][b4]xfade=transition=custom:duration={d:.4}:offset=0:expr='{e}'");
    // `P` berjalan dari 1 ke 0; bentuk membesar dari tengah sampai menutup semua sudut.
    let far = (w as f64).hypot(h as f64) / 2.0;
    let r = |k: f64| format!("max(1,(1-P)*(0.3+0.7*(1-P))*{:.1})", far * k);
    // Gerak yang makin cepat menuju tengah, lalu melambat sesudahnya.
    let inn = format!("pow(min(t/{:.4},1),3)", d / 2.0);
    let out = format!("pow(1-clip((t-{0:.4})/{0:.4},0,1),3)", d / 2.0);
    let swap = format!("[a1][b1]overlay=0:0:enable='gte(t,{:.4})'", d / 2.0 - 0.001);
    let mirror = format!("pad={}:{}:{}:{},fillborders=left={2}:right={2}:top={3}:bottom={3}:mode=mirror", w * 2, h * 2, w / 2, h / 2);
    // Kabur bertingkat di sekitar tengah: (mulai, ukuran).
    let soft = |l: &[(f64, u32)]| l.iter().map(|(a, s)| format!(",avgblur={}:enable='between(t,{:.4},{:.4})'", (*s).max(1), d * a, d * (1.0 - a))).collect::<String>();
    match kind {
        "whip" | "whipup" => {
            let dir = |s: u32| if kind == "whip" { format!("sizeX={s}:sizeY=1") } else { format!("sizeX=1:sizeY={s}") };
            let on = |a: f64, b: f64| format!("enable='between(t,{:.4},{:.4})'", d * a, d * b);
            let big = if kind == "whip" { w } else { h };
            format!("[a][b]xfade=transition={}:duration={d:.4}:offset=0,avgblur={}:{},avgblur={}:{},avgblur={}:{}",
                if kind == "whip" { "smoothleft" } else { "smoothup" }, dir(big / 60), on(0.08, 0.92), dir(big / 24), on(0.2, 0.8), dir(big / 14), on(0.34, 0.66))
        }
        // Berganti di tengah gerakan tercepat; tepi yang kosong diisi cerminan gambarnya.
        "zoomlewat" => format!("[a]scale=w='2*trunc({w}*(1+1.1*{inn})/2)':h='2*trunc({h}*(1+1.1*{inn})/2)':eval=frame,crop={w}:{h},setsar=1[a1];\
            [b]{mirror},scale=w='2*trunc({w}*(1-0.32*{out}))':h='2*trunc({h}*(1-0.32*{out}))':eval=frame,crop={w}:{h},setsar=1[b1];{swap}{}", soft(&[(0.3, w / 200), (0.4, w / 90)])),
        "spin" => format!("[a]{mirror},rotate=a='0.8*{inn}':ow={w}:oh={h},setsar=1[a1];[b]{mirror},rotate=a='-0.8*{out}':ow={w}:oh={h},setsar=1[b1];{swap}{}", soft(&[(0.28, w / 220), (0.38, w / 100)])),
        "kilat" => format!("[a]eq=brightness='0.95*{inn}':eval=frame[a1];[b]eq=brightness='0.95*{out}':eval=frame,scale=w='2*trunc({w}*(1+0.1*{out})/2)':h='2*trunc({h}*(1+0.1*{out})/2)':eval=frame,crop={w}:{h},setsar=1[b1];{swap}"),
        "lightleak" => {
            let blob = |k: f64, at: f64, wide: f64| format!("{k}*sin(PI*min(T/{d:.4},1))*exp(-pow((X/W-({at}+1.5*T/{d:.4}))/{wide},2)-pow((Y/H-0.4)/0.9,2))");
            let ch = |k: f64, k2: f64| format!("min(255,{}+{})", blob(k, -0.35, 0.3), blob(k2, -0.05, 0.16));
            format!("color=black:s={}x{}:r={FPS}:d={d:.4},format=gbrp,geq=r='{}':g='{}':b='{}',scale={w}:{h}:flags=bicubic,setsar=1[lk];[a][b]xfade=transition=fade:duration={:.4}:offset={:.4},format=gbrp[m];[m][lk]blend=all_mode=screen:shortest=1",
                even(w as f64 / 8.0), even(h as f64 / 8.0), ch(255.0, 230.0), ch(120.0, 170.0), ch(35.0, 90.0), d, 0)
        }
        "glitch" => {
            let on = |a: f64, b: f64| format!("enable='between(t,{:.4},{:.4})'", d * a, d * b);
            let s = w / 40;
            let mut f = String::from("[a]null[a1];[b]null[b1];") + &swap + ",split=4[g0][g1][g2][g3];";
            // Tiga pita gambar terlempar ke samping pada saat yang berbeda.
            for (i, (y, tall, x, a, b)) in [(0.14, 0.12, 0.07, 0.15, 0.45), (0.46, 0.18, -0.1, 0.35, 0.65), (0.74, 0.1, 0.05, 0.55, 0.85)].into_iter().enumerate() {
                let (y, tall) = (even(h as f64 * y), even(h as f64 * tall));
                f += &format!("[g{}]crop={w}:{tall}:0:{y}[p{i}];[{}][p{i}]overlay=x={:.0}:y={y}:{}[q{i}];", i + 1, if i == 0 { "g0".into() } else { format!("q{}", i - 1) }, w as f64 * x, on(a, b));
            }
            f + &format!("[q2]rgbashift=rh=-{s}:bh={s}:{},rgbashift=rh={}:bh=-{}:gv=6:{},noise=alls=26:allf=t:{}", on(0.1, 0.42), s * 2, s * 2, on(0.42, 0.7), on(0.1, 0.8))
        }
        "fokus" => format!("[a][b]xfade=transition=fade:duration={:.4}:offset={:.4},trim=0:{d:.4}{}", d, 0, soft(&[(0.06, w / 320), (0.16, w / 220), (0.26, w / 150), (0.36, w / 110)])),
        // Bagian gelap berganti lebih dulu.
        "luma" => own("B+(A-B)*clip((a0(X,Y)/255-(1-P)*1.25+0.25)/0.25,0,1)".into()),
        "hatibuka" => {
            let (x, y) = (format!("((X-W/2)/{})", r(1.6)), format!("((H*0.46-Y)/{})", r(1.6)));
            own(format!("if(lte(pow({x}*{x}+{y}*{y}-1,3)-{x}*{x}*{y}*{y}*{y},0),B,A)"))
        }
        "bintangbuka" => {
            // Jari-jari berayun lima kali di sepanjang lingkaran, jadi ujungnya lima.
            let tip = "abs(2*mod(atan2(X-W/2,H/2-Y)/(2*PI)*5+5.5,1)-1)";
            own(format!("if(lte(hypot(X-W/2,Y-H/2),{}*(0.4+0.6*pow(1-{tip},1.6))),B,A)", r(2.6)))
        }
        "ketupatbuka" => own(format!("if(lte(abs(X-W/2)+abs(Y-H/2),{}),B,A)", r(1.45))),
        _ => format!("[a][b]xfade=transition={kind}:duration={d:.4}:offset=0"),
    }
}

/// Mode campuran lapisan, dengan nama yang sama di FFmpeg dan di shader pratinjau.
pub const BLENDS: &[(&str, &str)] = &[
    ("screen", "Screen"), ("multiply", "Multiply"), ("overlay", "Overlay"), ("addition", "Add"), ("lighten", "Lighten"), ("darken", "Darken"), ("hardlight", "Hard light"),
    ("difference", "Difference"),
];

/// Bentuk speed ramp siap pakai.
pub const RAMPS: &[(&str, &str, &[[f64; 2]])] = &[
    ("montase", "Montage", &[[0.0, 2.5], [0.3, 0.4], [0.5, 0.4], [0.7, 2.5], [1.0, 2.5]]), ("hero", "Hero", &[[0.0, 3.0], [0.35, 3.0], [0.45, 0.4], [0.65, 0.4], [0.75, 3.0], [1.0, 3.0]]),
    ("bullet", "Bullet", &[[0.0, 4.0], [0.4, 4.0], [0.48, 0.3], [0.58, 0.3], [0.66, 4.0], [1.0, 4.0]]), ("lompat", "Jump cut", &[[0.0, 0.7], [0.4, 0.7], [0.45, 4.0], [0.55, 4.0], [0.6, 0.7], [1.0, 0.7]]),
    ("melesat", "Flash in", &[[0.0, 4.0], [0.3, 3.0], [0.6, 0.8], [1.0, 0.8]]), ("pergi", "Flash out", &[[0.0, 0.8], [0.4, 0.8], [0.7, 3.0], [1.0, 4.0]]),
];

/// GIF beranimasi dengan jeda antarframe yang seragam, supaya pratinjau bisa menghitung framenya sendiri.
pub const GIF_FPS: f64 = 20.0;
pub async fn even_gif(settings: &Settings, src: &Path) -> Result<PathBuf> {
    let out = cache(settings, &(src, "gif1"), &src.to_string_lossy(), "gif")?;
    if !out.exists() {
        let tmp = out.with_extension("tmp.gif");
        let mut c = proc::cmd(&settings.ffmpeg_path);
        c.args(["-v", "error", "-y", "-t", "30", "-i"]).arg(src)
            .args(["-filter_complex", &format!("fps={GIF_FPS},scale='min(600,iw)':-1:flags=lanczos,split[a][b];[a]palettegen=reserve_transparent=1[p];[b][p]paletteuse=alpha_threshold=128"), "-loop", "0"]).arg(&tmp);
        proc::run(c, Duration::from_secs(300), "GIF").await?;
        std::fs::rename(tmp, &out)?;
    }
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
        bail!("gambar tidak bisa diambil di waktu ini");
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
    let o = proc::run(c, Duration::from_secs(600), "deteksi beat").await?;
    let pcm: Vec<f64> = o.stdout.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0).collect();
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
    ("segitiga", "Segitiga", 1.15), ("bintang", "Bintang", 1.0), ("hati", "Hati", 1.1), ("balon", "Balon kata", 1.4), ("bingkai", "Frame", 1.6),
    ("ledakan", "Ledakan", 1.3), ("kilat", "Kilat", 0.7), ("centang", "Centang", 1.25), ("silang", "Silang", 1.0), ("ketupat", "Diamond", 1.0), ("segienam", "Segi enam", 1.15),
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
        "ketupat" => poly(&mut p, &[(0.5, 0.), (1., 0.5), (0.5, 1.), (0., 0.5)]),
        "segienam" => poly(&mut p, &[(0.25, 0.), (0.75, 0.), (1., 0.5), (0.75, 1.), (0.25, 1.), (0., 0.5)]),
        "kilat" => poly(&mut p, &[(0.62, 0.), (0.05, 0.56), (0.45, 0.56), (0.3, 1.), (0.97, 0.38), (0.56, 0.38), (0.88, 0.)]),
        "centang" => poly(&mut p, &[(0., 0.55), (0.14, 0.38), (0.36, 0.62), (0.86, 0.02), (1., 0.18), (0.37, 0.98)]),
        "silang" => poly(&mut p, &[(0.18, 0.), (0.5, 0.32), (0.82, 0.), (1., 0.18), (0.68, 0.5), (1., 0.82), (0.82, 1.), (0.5, 0.68), (0.18, 1.), (0., 0.82), (0.32, 0.5), (0., 0.18)]),
        "ledakan" => {
            // Panjang duri bergantian tidak sama supaya tampak seperti ledakan komik.
            let pts: Vec<(f32, f32)> = (0..24).map(|i| {
                let (a, r) = (std::f32::consts::PI * (i as f32 / 12.0 - 0.5), if i % 2 == 1 { 0.33 } else { [0.5, 0.43, 0.49, 0.41][i / 2 % 4] });
                (0.5 + r * a.cos(), 0.5 + r * a.sin())
            }).collect();
            poly(&mut p, &pts)
        }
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

/// Emoji sebagai gambar transparan.
pub fn emoji_png(settings: &Settings, e: &str) -> Result<PathBuf> {
    let out = cache(settings, &(e, "emoji1"), "", "png")?;
    if !out.exists() {
        crate::emoji::png(e, &out)?;
    }
    Ok(out)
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
        assert_eq!(Fx { speed: 99.0, ..Default::default() }.checked().unwrap().speed, 10.0);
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
