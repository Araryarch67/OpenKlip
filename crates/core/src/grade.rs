//! Warna lanjutan. Semuanya dihitung menjadi tabel warna (LUT) yang sama untuk pratinjau dan hasil render.

use crate::config::Settings;
use crate::fx;
use crate::motion::{self, Cut};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub type Rgb = [f64; 3];

/// Nilai -1 sampai 1 kecuali disebut lain; nol = tidak berubah.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grade {
    pub highlights: f64,
    pub shadows: f64,
    pub whites: f64,
    pub blacks: f64,
    pub tint: f64,
    pub vibrance: f64,
    /// Titik kurva [masuk, keluar] 0–1; kosong = lurus.
    pub curve: Vec<[f64; 2]>,
    pub curve_r: Vec<[f64; 2]>,
    pub curve_g: Vec<[f64; 2]>,
    pub curve_b: Vec<[f64; 2]>,
    /// [hue, saturasi, terang] untuk tiap `BANDS`.
    pub hsl: [[f64; 3]; 8],
    /// Roda warna: [merah, hijau, biru, terang].
    pub lift: [f64; 4],
    pub gamma: [f64; 4],
    pub gain: [f64; 4],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub second: Vec<Second>,
    /// Kurva per kanal hasil menyamakan warna dengan klip lain.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matched: Vec<Vec<[f64; 2]>>,
    /// Kekuatan seluruh warna lanjutan, 0–1.
    pub strength: f64,
}

/// Koreksi yang hanya mengenai warna atau area tertentu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Second {
    /// Pilih menurut warna; mati = semua warna di dalam area.
    pub by_color: bool,
    /// Pusat warna 0–360 dan lebarnya dalam derajat.
    pub hue: f64,
    pub range: f64,
    /// Kepekatan paling rendah yang ikut, 0–1.
    pub min_sat: f64,
    /// Bagian gambar; kosong = seluruhnya.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Cut>,
    pub shift: f64,
    pub saturation: f64,
    pub light: f64,
    pub contrast: f64,
    pub temperature: f64,
}

pub const BANDS: &[(&str, f64, &str)] = &[
    ("Merah", 0.0, "#e5484d"), ("Oranye", 30.0, "#f08c3a"), ("Kuning", 60.0, "#e8d33f"), ("Hijau", 120.0, "#46a758"),
    ("Aqua", 180.0, "#3fc6c6"), ("Biru", 230.0, "#4a7dea"), ("Ungu", 275.0, "#8e5ce6"), ("Magenta", 320.0, "#d94fc0"),
];
pub const MAX_SECOND: usize = 4;
/// Banyaknya koreksi berbatas area; maskernya memakai satu kanal gambar masing-masing.
pub const MAX_AREA: usize = 3;
pub const SIZE: usize = 33;
// Matriks warnanya disebut jelas di kedua arah supaya rona tidak bergeser.
const RGB: &str = "scale=in_color_matrix=bt709:in_range=tv,format=gbrp,setsar=1";
const YUV: &str = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setsar=1";

impl Default for Grade {
    fn default() -> Self {
        Grade {
            highlights: 0.0, shadows: 0.0, whites: 0.0, blacks: 0.0, tint: 0.0, vibrance: 0.0, curve: vec![], curve_r: vec![], curve_g: vec![], curve_b: vec![], hsl: [[0.0; 3]; 8],
            lift: [0.0; 4], gamma: [0.0; 4], gain: [0.0; 4], second: vec![], matched: vec![], strength: 1.0,
        }
    }
}

impl Default for Second {
    fn default() -> Self {
        Second { by_color: true, hue: 0.0, range: 50.0, min_sat: 0.12, area: None, shift: 0.0, saturation: 0.0, light: 0.0, contrast: 0.0, temperature: 0.0 }
    }
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn luma(c: Rgb) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn to_hsl(c: Rgb) -> Rgb {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    if d < 1e-9 {
        return [0.0, 0.0, l];
    }
    let h = if hi == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
    [h * 60.0, d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-9), l]
}

fn from_hsl([h, s, l]: Rgb) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let f = |n: f64| {
        let k = (n + h / 60.0).rem_euclid(6.0);
        l + c * (((k - 3.0).abs() - 1.0).clamp(0.0, 1.0) - 0.5)
    };
    [f(0.0), f(4.0), f(2.0)]
}

/// Jarak terpendek di lingkaran warna, bertanda.
fn away(h: f64, from: f64) -> f64 {
    (h - from + 180.0).rem_euclid(360.0) - 180.0
}

/// Kurva halus yang tidak pernah melewati titik-titiknya (Hermite monoton).
pub fn curve(p: &[[f64; 2]], x: f64) -> f64 {
    let n = p.len();
    if n < 2 {
        return x;
    }
    if x <= p[0][0] {
        return p[0][1];
    }
    if x >= p[n - 1][0] {
        return p[n - 1][1];
    }
    let slope = |i: usize| (p[i + 1][1] - p[i][1]) / (p[i + 1][0] - p[i][0]).max(1e-6);
    let i = p.windows(2).position(|w| x < w[1][0]).unwrap_or(n - 2);
    let tangent = |k: usize| {
        if k == 0 {
            return slope(0);
        }
        if k == n - 1 {
            return slope(n - 2);
        }
        let (a, b) = (slope(k - 1), slope(k));
        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
    };
    let h = p[i + 1][0] - p[i][0];
    let t = (x - p[i][0]) / h.max(1e-6);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * p[i][1] + (t3 - 2.0 * t2 + t) * h * tangent(i) + (3.0 * t2 - 2.0 * t3) * p[i + 1][1] + (t3 - t2) * h * tangent(i + 1)
}

fn tidy_curve(p: &mut Vec<[f64; 2]>) -> Result<()> {
    if p.len() > 24 || p.iter().flatten().any(|x| !x.is_finite()) {
        bail!("titik kurva tidak valid");
    }
    p.iter_mut().for_each(|q| *q = q.map(|x| x.clamp(0.0, 1.0)));
    p.sort_by(|a, b| a[0].total_cmp(&b[0]));
    p.dedup_by(|a, b| a[0] - b[0] < 0.005);
    if p.len() < 2 || p.iter().all(|q| (q[0] - q[1]).abs() < 1e-3) {
        p.clear();
    }
    Ok(())
}

impl Second {
    fn weight(&self, [h, s, _]: Rgb) -> f64 {
        if !self.by_color {
            return 1.0;
        }
        let half = self.range / 2.0;
        (1.0 - smooth(half * 0.6, half * 1.4 + 1.0, away(h, self.hue).abs())) * smooth(self.min_sat * 0.5, self.min_sat + 0.02, s)
    }

    fn apply(&self, c: Rgb) -> Rgb {
        let hsl = to_hsl(c.map(|x| x.clamp(0.0, 1.0)));
        let w = self.weight(hsl);
        if w <= 0.0 {
            return c;
        }
        let s = hsl[1] * if self.saturation > 0.0 { 1.0 + self.saturation * 1.5 } else { 1.0 + self.saturation };
        let l = 0.5 + (hsl[2] - 0.5) * (1.0 + self.contrast * 0.8) + self.light * 0.3;
        let mut n = from_hsl([hsl[0] + self.shift, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0)]);
        n[0] *= 1.0 + 0.2 * self.temperature;
        n[2] *= 1.0 - 0.2 * self.temperature;
        std::array::from_fn(|i| c[i] + (n[i] - c[i]) * w)
    }
}

impl Grade {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn checked(mut self) -> Result<Self> {
        for x in [&mut self.highlights, &mut self.shadows, &mut self.whites, &mut self.blacks, &mut self.tint, &mut self.vibrance] {
            *x = x.clamp(-1.0, 1.0);
        }
        self.hsl.iter_mut().flatten().chain(&mut self.lift).chain(&mut self.gamma).chain(&mut self.gain).for_each(|x| *x = x.clamp(-1.0, 1.0));
        self.strength = self.strength.clamp(0.0, 1.0);
        for c in [&mut self.curve, &mut self.curve_r, &mut self.curve_g, &mut self.curve_b] {
            tidy_curve(c)?;
        }
        if !self.matched.is_empty() && self.matched.len() != 3 {
            bail!("matched harus berisi tiga kurva");
        }
        self.matched.iter_mut().try_for_each(tidy_curve)?;
        if self.matched.iter().all(Vec::is_empty) {
            self.matched.clear();
        }
        if self.second.len() > MAX_SECOND || self.second.iter().filter(|s| s.area.is_some()).count() > MAX_AREA {
            bail!("paling banyak {MAX_SECOND} koreksi sekunder, {MAX_AREA} di antaranya memakai area");
        }
        for s in &mut self.second {
            (s.hue, s.range, s.min_sat, s.shift) = (s.hue.rem_euclid(360.0), s.range.clamp(5.0, 360.0), s.min_sat.clamp(0.0, 1.0), s.shift.clamp(-180.0, 180.0));
            for x in [&mut s.saturation, &mut s.light, &mut s.contrast, &mut s.temperature] {
                *x = x.clamp(-1.0, 1.0);
            }
            s.area = s.area.take().map(Cut::checked).transpose()?;
        }
        Ok(self)
    }

    /// Warna satu piksel, tanpa koreksi yang dibatasi area.
    pub fn apply(&self, src: Rgb) -> Rgb {
        let mut c = src;
        for (x, m) in c.iter_mut().zip(&self.matched) {
            *x = curve(m, *x);
        }
        c = [c[0] * (1.0 + 0.08 * self.tint), c[1] * (1.0 - 0.15 * self.tint), c[2] * (1.0 + 0.08 * self.tint)];
        let l = luma(c).clamp(0.0, 1.0);
        // Dikerjakan satu per satu; tiap langkah selalu menaik, jadi urutan gelap ke terang tidak pernah terbalik.
        let mut n = l;
        n += 0.42 * self.shadows * (1.0 - smooth(0.05, 0.6, n)) * if self.shadows > 0.0 { (1.0 - n).min(0.6) } else { n };
        n += 0.42 * self.highlights * smooth(0.2, 1.0, n) * if self.highlights > 0.0 { 1.0 - n } else { n };
        n += 0.25 * self.whites * n.powi(3);
        n += 0.2 * self.blacks * (1.0 - n.min(1.0)).powi(4);
        // Perbandingan terang menjaga warnanya; dekat hitam dipakai penjumlahan supaya tidak meledak.
        let (k, near) = (n.max(0.0) / l.max(1e-3), 1.0 - smooth(0.0, 0.12, l));
        c = c.map(|x| x * k * (1.0 - near) + (x + n - l) * near);
        for (i, x) in c.iter_mut().enumerate() {
            let (a, g, b) = (self.lift[i] + self.lift[3], self.gamma[i] + self.gamma[3], self.gain[i] + self.gain[3]);
            *x += 0.3 * a * (1.0 - x.clamp(0.0, 1.0));
            *x *= 1.0 + 0.6 * b;
            if g != 0.0 {
                *x = x.max(0.0).powf(2f64.powf(-g));
            }
            *x = x.clamp(0.0, 1.0);
        }
        for (x, p) in c.iter_mut().zip([&self.curve_r, &self.curve_g, &self.curve_b]) {
            *x = curve(p, curve(&self.curve, *x)).clamp(0.0, 1.0);
        }
        if self.hsl.iter().flatten().any(|x| *x != 0.0) || self.vibrance != 0.0 {
            let [h, s, l] = to_hsl(c);
            let mut d = [0.0; 3];
            for (i, b) in BANDS.iter().enumerate() {
                let next = away(BANDS[(i + 1) % 8].1, b.1);
                let last = -away(BANDS[(i + 7) % 8].1, b.1);
                let x = away(h, b.1);
                let w = 1.0 - smooth(0.0, 1.0, if x >= 0.0 { x / next } else { -x / last });
                (0..3).for_each(|k| d[k] += w * self.hsl[i][k]);
            }
            // Abu-abu tidak punya warna, jadi tidak ikut berubah.
            let w = smooth(0.02, 0.2, s);
            let vib = self.vibrance * if self.vibrance > 0.0 { 1.0 - s } else { 0.8 };
            let k = (1.0 + d[1] * w * if d[1] > 0.0 { 1.5 } else { 1.0 }) * (1.0 + vib);
            c = from_hsl([h + 40.0 * d[0] * w, (s * k).clamp(0.0, 1.0), (l + 0.35 * d[2] * w * (1.0 - (2.0 * l - 1.0).abs())).clamp(0.0, 1.0)]);
        }
        for s in self.second.iter().filter(|s| s.area.is_none()) {
            c = s.apply(c);
        }
        std::array::from_fn(|i| (src[i] + (c[i] - src[i]) * self.strength).clamp(0.0, 1.0))
    }

    pub fn areas(&self) -> Vec<(&Second, &Cut)> {
        self.second.iter().filter_map(|s| s.area.as_ref().map(|a| (s, a))).collect()
    }

    /// Warna satu piksel di letak (u, v) 0–1 pada gambar berukuran `size`.
    pub fn at(&self, c: Rgb, (u, v): (f64, f64), (w, h): (f64, f64)) -> Rgb {
        let mut c = self.apply(c);
        for (s, a) in self.areas() {
            let (n, m) = (s.apply(c), a.value(u * w, v * h, w, h) * self.strength);
            c = std::array::from_fn(|i| c[i] + (n[i] - c[i]) * m);
        }
        c
    }

    /// Tabel dasar, lalu satu tabel untuk tiap area.
    fn tables(&self) -> Vec<Vec<Rgb>> {
        let g = (0..SIZE.pow(3)).map(|i| [i % SIZE, i / SIZE % SIZE, i / SIZE / SIZE].map(|x| x as f64 / (SIZE - 1) as f64)).collect::<Vec<Rgb>>();
        let mut l = vec![g.iter().map(|c| self.apply(*c)).collect()];
        l.extend(self.areas().iter().map(|(s, _)| g.iter().map(|c| s.apply(*c).map(|x| x.clamp(0.0, 1.0))).collect()));
        l
    }

    /// Tulis tabel dan masker ke `dir`, lalu kembalikan rantai filter dari `[from]` ke `[to]`. `when` membatasi waktunya.
    /// `within` menahan seluruh koreksi di dalam satu masker.
    #[allow(clippy::too_many_arguments)]
    pub fn chain(&self, settings: &Settings, dir: &Path, tag: &str, (w, h): (u32, u32), when: Option<(f64, f64)>, within: Option<&Cut>, from: &str, to: &str) -> Result<String> {
        if let Some(cut) = within {
            std::fs::copy(motion::mask_file(settings, Some(cut), "", w, h, false)?, dir.join(format!("{tag}w.png")))?;
            let inner = self.chain(settings, dir, tag, (w, h), when, None, &format!("{tag}y"), &format!("{tag}z"))?;
            return Ok(format!("[{from}]split[{tag}x][{tag}y];{inner}movie={tag}w.png,format=gbrp,setsar=1[{tag}w];[{tag}x]{RGB}[{tag}p];[{tag}z]{RGB}[{tag}q];\
[{tag}p][{tag}q][{tag}w]maskedmerge,{YUV}[{to}];"));
        }
        let on = when.map(|(a, b)| format!(":enable='gte(t,{a:.4})*lt(t,{b:.4})'")).unwrap_or_default();
        let tables = self.tables();
        for (k, t) in tables.iter().enumerate() {
            let mut s = format!("LUT_3D_SIZE {SIZE}\n");
            t.iter().for_each(|c| s += &format!("{:.6} {:.6} {:.6}\n", c[0], c[1], c[2]));
            std::fs::write(dir.join(format!("{tag}{k}.cube")), s)?;
        }
        let mut f = format!("[{from}]{RGB},lut3d={tag}0.cube:interp=tetrahedral{on}");
        for (k, (_, a)) in self.areas().iter().enumerate() {
            let m = format!("{tag}{k}.png");
            std::fs::copy(motion::mask_file(settings, Some(a), "", w, h, false)?, dir.join(&m))?;
            // Kekuatan keseluruhan juga berlaku untuk area.
            let dim = if self.strength < 1.0 { format!(",lutrgb=r=val*{0:.4}:g=val*{0:.4}:b=val*{0:.4}", self.strength) } else { String::new() };
            f += &format!(",split[{tag}a{k}][{tag}b{k}];[{tag}b{k}]lut3d={tag}{}.cube:interp=tetrahedral[{tag}c{k}];movie={m},format=gbrp,setsar=1{dim}[{tag}m{k}];\
[{tag}a{k}][{tag}c{k}][{tag}m{k}]maskedmerge=enable='1{}'", k + 1, when.map(|(a, b)| format!("*gte(t,{a:.4})*lt(t,{b:.4})")).unwrap_or_default());
        }
        Ok(f + &format!(",{YUV}[{to}];"))
    }

    /// Tabel untuk shader pratinjau: tiap baris 33×33 warna, tabel area di bawahnya.
    pub fn strip(&self, settings: &Settings) -> Result<PathBuf> {
        let out = fx::cache(settings, &(self, "lut1"), "", "png")?;
        if !out.exists() {
            let t = self.tables();
            let img = image::RgbImage::from_fn((SIZE * SIZE) as u32, (SIZE * (1 + MAX_AREA)) as u32, |x, y| {
                let (r, b, g, k) = (x as usize % SIZE, x as usize / SIZE, y as usize % SIZE, y as usize / SIZE);
                let c = t.get(k).map(|t| t[r + g * SIZE + b * SIZE * SIZE]).unwrap_or_default();
                image::Rgb(c.map(|v| (v * 255.0).round() as u8))
            });
            img.save(&out)?;
        }
        Ok(out)
    }

    /// Masker semua area dalam satu gambar: merah, hijau, biru untuk area pertama sampai ketiga.
    pub fn mask(&self, settings: &Settings, aspect: f64) -> Result<Option<PathBuf>> {
        let a = self.areas();
        if a.is_empty() {
            return Ok(None);
        }
        let (w, h) = if aspect >= 1.0 { (640.0, (640.0 / aspect).max(2.0).round()) } else { ((640.0 * aspect).max(2.0).round(), 640.0) };
        let cuts: Vec<&Cut> = a.iter().map(|x| x.1).collect();
        let out = fx::cache(settings, &(&cuts, w, h, self.strength, "area1"), "", "png")?;
        if !out.exists() {
            image::RgbImage::from_fn(w as u32, h as u32, |x, y| {
                image::Rgb(std::array::from_fn(|i| cuts.get(i).map_or(0, |c| (c.value(x as f64 + 0.5, y as f64 + 0.5, w, h) * self.strength * 255.0).round() as u8)))
            }).save(&out)?;
        }
        Ok(Some(out))
    }
}

/// Kurva yang membuat sebaran warna `a` mirip `b`, per kanal.
pub fn matching(a: &[Rgb], b: &[Rgb]) -> Vec<Vec<[f64; 2]>> {
    let at = |l: &[Rgb], c: usize| -> Vec<f64> {
        let mut v: Vec<f64> = l.iter().map(|x| x[c]).collect();
        v.sort_by(f64::total_cmp);
        [0.02, 0.1, 0.25, 0.5, 0.75, 0.9, 0.98].iter().map(|q| v[((v.len() - 1) as f64 * q) as usize]).collect()
    };
    (0..3).map(|c| {
        let mut p = vec![[0.0, 0.0]];
        for (x, y) in at(a, c).into_iter().zip(at(b, c)) {
            // Lereng dibatasi supaya bidang rata tidak berubah jadi bergaris.
            let q = p[p.len() - 1];
            if x - q[0] > 0.02 && x < 0.99 {
                p.push([x, y.clamp(q[1] + 0.25 * (x - q[0]), q[1] + 3.0 * (x - q[0])).min(1.0)]);
            }
        }
        p.push([1.0, 1.0]);
        p
    }).collect()
}

/// Contoh warna dari beberapa titik waktu klip.
pub async fn sample(settings: &Settings, src: &str, at: &[f64]) -> Result<Vec<Rgb>> {
    let mut l = vec![];
    for t in at {
        let mut c = crate::proc::cmd(&settings.ffmpeg_path);
        c.args(["-v", "error", "-ss", &format!("{t:.3}"), "-i", src, "-frames:v", "1", "-vf", "scale=96:96:in_color_matrix=bt709:flags=area,format=rgb24", "-f", "rawvideo", "-"]);
        let o = crate::proc::run(c, std::time::Duration::from_secs(60), "baca warna").await?;
        l.extend(o.stdout.as_chunks::<3>().0.iter().map(|p| p.map(|x| x as f64 / 255.0)));
    }
    if l.is_empty() {
        bail!("warna klip tidak terbaca");
    }
    Ok(l)
}

/// Satu frame selebar 320 piksel untuk scope.
pub async fn still(settings: &Settings, src: &str, at: f64) -> Result<image::RgbImage> {
    let mut c = crate::proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-ss", &format!("{at:.4}"), "-i", src, "-frames:v", "1", "-vf", "scale=320:-2:in_color_matrix=bt709:flags=area,format=rgb24", "-c:v", "png", "-f", "image2pipe", "-"]);
    let o = crate::proc::run(c, std::time::Duration::from_secs(60), "ambil gambar").await?;
    if o.stdout.is_empty() {
        bail!("gambar tidak bisa diambil di waktu ini");
    }
    Ok(image::load_from_memory(&o.stdout)?.to_rgb8())
}

/// Warnai gambar kecil langsung di memori.
pub fn paint(img: &mut image::RgbImage, g: &Grade, within: Option<&Cut>, amount: f64) {
    if g.is_default() || amount <= 0.0 {
        return;
    }
    let (w, h) = (img.width() as f64, img.height() as f64);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
        let c = p.0.map(|c| c as f64 / 255.0);
        let k = amount * within.map_or(1.0, |m| m.value(x, y, w, h));
        let n = g.at(c, (x / w, y / h), (w, h));
        p.0 = std::array::from_fn(|i| ((c[i] + (n[i] - c[i]) * k).clamp(0.0, 1.0) * 255.0).round() as u8);
    }
}

pub const SCOPES: &[(&str, &str)] = &[("histogram", "Histogram"), ("waveform", "Waveform"), ("parade", "RGB parade"), ("vectorscope", "Vectorscope")];

/// Gambar skop dari satu frame, beserta angka ringkasnya.
pub fn scope(settings: &Settings, img: &image::RgbImage, kind: &str) -> Result<(PathBuf, serde_json::Value)> {
    if !SCOPES.iter().any(|s| s.0 == kind) {
        bail!("jenis scope tidak dikenal");
    }
    const W: usize = 320;
    const H: usize = 160;
    let side = if kind == "vectorscope" { 240 } else { 0 };
    let (w, h) = if side > 0 { (side, side) } else { (W, H) };
    let mut bins = vec![[0f64; 3]; w * h];
    let mut hist = [[0f64; 256]; 3];
    let (mut dark, mut bright, mut sum) = (0, 0, 0.0);
    for (x, _, p) in img.enumerate_pixels() {
        let c = p.0.map(|v| v as f64 / 255.0);
        let l = luma(c);
        sum += l;
        dark += usize::from(p.0.iter().all(|v| *v <= 2));
        bright += usize::from(p.0.iter().any(|v| *v >= 253));
        (0..3).for_each(|i| hist[i][p.0[i] as usize] += 1.0);
        let u = x as f64 / img.width() as f64;
        let row = |v: f64| ((1.0 - v) * (h - 1) as f64).round() as usize;
        match kind {
            "waveform" => (0..3).for_each(|i| bins[row(l) * w + (u * w as f64) as usize][i] += 1.0),
            "parade" => (0..3).for_each(|i| bins[row(c[i]) * w + ((u + i as f64) / 3.0 * w as f64) as usize][i] += 1.0),
            "vectorscope" => {
                let (cb, cr) = ((c[2] - l) / 1.8556, (c[0] - l) / 1.5748);
                let (px, py) = (((cb + 0.5) * (w - 1) as f64) as usize, ((0.5 - cr) * (h - 1) as f64) as usize);
                (0..3).for_each(|i| bins[py.min(h - 1) * w + px.min(w - 1)][i] += 0.25 + c[i]);
            }
            _ => {}
        }
    }
    let n = (img.width() * img.height()) as f64;
    if kind == "histogram" {
        let mut top: Vec<f64> = hist.iter().flatten().copied().collect();
        top.sort_by(f64::total_cmp);
        let top = top[top.len() - 8].max(1.0);
        for x in 0..w {
            for i in 0..3 {
                let v = hist[i][x * 255 / (w - 1)];
                let y = ((v / top).min(1.0).sqrt() * h as f64) as usize;
                (h - y..h).for_each(|y| bins[y * w + x][i] = 1.0);
            }
        }
    }
    let gain = if kind == "histogram" { 0.75 } else { 14.0 * (w * h) as f64 / n / 60.0 };
    let mut out = image::RgbImage::from_fn(w as u32, h as u32, |x, y| {
        let b = bins[y as usize * w + x as usize];
        image::Rgb(b.map(|v| ((if kind == "histogram" { v * gain } else { 1.0 - (-v * gain).exp() }) * 235.0 + 16.0).min(255.0) as u8))
    });
    let mut dot = |x: f64, y: f64, c: u8| {
        if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
            let p = out.get_pixel_mut(x as u32, y as u32);
            p.0 = p.0.map(|v| v.max(c));
        }
    };
    if side > 0 {
        let m = (w - 1) as f64 / 2.0;
        (0..720).for_each(|a| {
            let (s, c) = (a as f64 / 2.0).to_radians().sin_cos();
            dot(m + c * m * 0.98, m + s * m * 0.98, 70);
        });
        // Garis warna kulit.
        (0..(m as usize)).for_each(|r| dot(m - r as f64 * 0.545, m - r as f64 * 0.838, 110));
        (0..w).for_each(|x| { dot(x as f64, m, 50); dot(m, x as f64, 50) });
    } else {
        for q in [0.0, 0.25, 0.5, 0.75, 1.0] {
            (0..if kind == "histogram" { h } else { w }).step_by(3).for_each(|i| if kind == "histogram" { dot(q * (w - 1) as f64, i as f64, 60) } else { dot(i as f64, q * (h - 1) as f64, 60) });
        }
    }
    // Nama berkas bergantung pada isinya, jadi gambar baru selalu dimuat ulang.
    let mut key = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(out.as_raw(), &mut key);
    let dir = std::path::absolute(settings.work_dir.join("scope"))?;
    std::fs::create_dir_all(&dir)?;
    let p = dir.join(format!("s{:016x}.png", std::hash::Hasher::finish(&key)));
    if !p.exists() {
        let mut old: Vec<_> = std::fs::read_dir(&dir)?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with('s')).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        old.sort();
        let extra = old.len().saturating_sub(12);
        old.into_iter().take(extra).for_each(|x| { let _ = std::fs::remove_file(x.1); });
        out.save(&p)?;
    }
    let pc = |v: usize| (v as f64 / n * 1000.0).round() / 10.0;
    Ok((p, serde_json::json!({"rata_terang":(sum / n * 100.0).round(),"persen_hitam":pc(dark),"persen_putih":pc(bright)})))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Rgb, b: Rgb, e: f64) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < e)
    }

    #[test]
    fn neutral_grade_changes_nothing() {
        let g = Grade::default();
        for c in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.2, 0.7, 0.4], [0.9, 0.1, 0.05], [0.01, 0.02, 0.0]] {
            assert!(near(g.apply(c), c, 1e-9), "{c:?} {:?}", g.apply(c));
            assert!(near(from_hsl(to_hsl(c)), c, 1e-9), "{c:?}");
        }
        assert!(g.checked().unwrap().is_default());
    }

    #[test]
    fn each_control_moves_the_right_part() {
        let gray = |v: f64| [v; 3];
        let l = |g: &Grade, v: f64| luma(g.apply(gray(v)));
        let hi = Grade { highlights: -1.0, ..Default::default() };
        assert!(l(&hi, 0.9) < 0.75 && (l(&hi, 0.1) - 0.1).abs() < 0.01);
        let sh = Grade { shadows: 1.0, ..Default::default() };
        assert!(l(&sh, 0.15) > 0.25 && (l(&sh, 0.9) - 0.9).abs() < 0.01);
        // Terang tetap berurutan, tidak ada bagian yang terbalik.
        for g in [&hi, &sh, &Grade { highlights: 1.0, whites: 1.0, blacks: -1.0, shadows: -1.0, ..Default::default() }, &Grade { highlights: -1.0, whites: -1.0, blacks: 1.0, shadows: 1.0, ..Default::default() }] {
            let v: Vec<f64> = (0..=50).map(|i| l(g, i as f64 / 50.0)).collect();
            assert!(v.windows(2).all(|w| w[1] >= w[0] - 1e-6), "{v:?}");
        }
        let mut blue = Grade::default();
        blue.hsl[5] = [0.0, -1.0, 0.0];
        assert!(to_hsl(blue.apply([0.29, 0.42, 0.92]))[1] < 0.1);
        assert!(near(blue.apply([0.9, 0.2, 0.1]), [0.9, 0.2, 0.1], 1e-6) && near(blue.apply(gray(0.5)), gray(0.5), 1e-6));
        let warm = Grade { gain: [0.3, 0.0, -0.3, 0.0], ..Default::default() }.apply(gray(0.6));
        assert!(warm[0] > warm[1] && warm[1] > warm[2]);
        let red = Grade { second: vec![Second { hue: 0.0, saturation: -1.0, ..Default::default() }], ..Default::default() };
        assert!(to_hsl(red.apply([0.8, 0.1, 0.1]))[1] < 0.05 && near(red.apply([0.1, 0.8, 0.1]), [0.1, 0.8, 0.1], 1e-6));
        assert!(near(Grade { strength: 0.0, ..red }.apply([0.8, 0.1, 0.1]), [0.8, 0.1, 0.1], 1e-9));
    }

    #[test]
    fn curves_pass_through_points_and_stay_monotone() {
        let p = [[0.0, 0.0], [0.25, 0.1], [0.75, 0.9], [1.0, 1.0]];
        assert!(p.iter().all(|q| (curve(&p, q[0]) - q[1]).abs() < 1e-9));
        let v: Vec<f64> = (0..=100).map(|i| curve(&p, i as f64 / 100.0)).collect();
        assert!(v.windows(2).all(|w| w[1] >= w[0]));
        assert!(Grade { curve: vec![[0.0, 0.0], [1.0, 1.0]], ..Default::default() }.checked().unwrap().is_default());
        assert!(Grade { curve: vec![[f64::NAN, 0.0], [1.0, 1.0]], ..Default::default() }.checked().is_err());
        assert!(Grade { second: vec![Second::default(); 5], ..Default::default() }.checked().is_err());
    }

    #[test]
    fn matching_brings_colours_together() {
        let b: Vec<Rgb> = (0..1000).map(|i| { let v = i as f64 / 999.0; [0.1 + 0.8 * v, 0.1 + 0.7 * v, 0.1 + 0.5 * v] }).collect();
        let a: Vec<Rgb> = b.iter().map(|c| [c[0] * 0.7, c[1] * 0.8, (c[2] * 1.3).min(1.0)]).collect();
        let g = Grade { matched: matching(&a, &b), ..Default::default() }.checked().unwrap();
        let off = |l: &[Rgb]| l.iter().zip(&b).map(|(x, y)| (0..3).map(|i| (x[i] - y[i]).abs()).sum::<f64>()).sum::<f64>() / b.len() as f64;
        let after: Vec<Rgb> = a.iter().map(|c| g.apply(*c)).collect();
        assert!(off(&after) < off(&a) * 0.2, "{} {}", off(&after), off(&a));
    }
}
