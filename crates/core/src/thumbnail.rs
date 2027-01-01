//! Thumbnail: orangnya dipotong dari footage dengan MODNet (Apache 2.0) di komputer ini, lalu disusun bersama
//! latar dari momen yang sama dan teks pendek.

use crate::config::Settings;
use crate::db::Db;
use crate::editor::{Doc, Look, VideoItem};
use crate::facecam::Cam;
use crate::{letters, proc, wajah};
use anyhow::{Context, Result, bail, ensure};
use image::imageops::{self, FilterType};
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};
use tract_onnx::prelude::*;

pub const MODEL_URL: &str = "https://huggingface.co/Xenova/modnet/resolve/main/onnx/model.onnx";
pub const MODEL_SHA: &str = "07c308cf0fc7e6e8b2065a12ed7fc07e1de8febb7dc7839d7b7f15dd66584df9";
const SIDE: usize = 512;
/// Ukuran cuplikan yang dipakai untuk gambar jadi.
const FULL: (u32, u32) = (1920, 1080);
const FONT: &[u8] = include_bytes!("../assets/Bangers-Regular.ttf");
/// Warna kata yang disorot, satu untuk tiap pilihan.
const ACCENTS: [[u8; 3]; 3] = [[255, 214, 10], [255, 77, 61], [86, 235, 120]];

type Net = Arc<TypedRunnableModel>;

pub fn model() -> PathBuf {
    crate::paths::data_dir().join("models").join("modnet.onnx")
}

fn net(path: &Path) -> Result<Net> {
    static NET: Mutex<Option<(PathBuf, Net)>> = Mutex::new(None);
    let mut n = NET.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, n)) = n.as_ref().filter(|x| x.0 == path) {
        return Ok(n.clone());
    }
    let load = || -> TractResult<Net> {
        tract_onnx::onnx().model_for_path(path)?.with_input_fact(0, f32::fact([1, 3, SIDE, SIDE]).into())?.into_optimized()?.into_runnable()
    };
    let m = load().map_err(|e| anyhow::anyhow!("model pemotong orang: {e:#}"))?;
    *n = Some((path.into(), m.clone()));
    Ok(m)
}

/// Seberapa tiap piksel milik orang, 0–1, seukuran gambarnya.
fn matte(path: &Path, img: &RgbImage) -> Result<Vec<f32>> {
    let net = net(path)?;
    let (w, h) = img.dimensions();
    let small = imageops::resize(img, SIDE as u32, SIDE as u32, FilterType::Triangle);
    let mut input = tract_ndarray::Array4::<f32>::zeros((1, 3, SIDE, SIDE));
    for (x, y, p) in small.enumerate_pixels() {
        for c in 0..3 {
            input[[0, c, y as usize, x as usize]] = p[c] as f32 / 127.5 - 1.0;
        }
    }
    let out = net.run(tvec!(Tensor::from(input).into()))?;
    let a = out[0].to_plain_array_view::<f32>()?;
    ensure!(a.len() == SIDE * SIDE, "keluaran model pemotong orang tidak dikenal");
    let flat: image::ImageBuffer<image::Luma<f32>, Vec<f32>> = image::ImageBuffer::from_raw(SIDE as u32, SIDE as u32, a.iter().copied().collect()).context("matte")?;
    // Tepinya dirapatkan sedikit supaya warna latar lama tidak ikut terbawa.
    Ok(imageops::resize(&flat, w, h, FilterType::CatmullRom).into_raw().into_iter().map(|a| ((a - 0.2) / 0.7).clamp(0.0, 1.0)).collect())
}

/// Cuplikan seukuran `w`×`h`; `fit` = gambarnya utuh dengan pinggiran hitam, bukan dipotong.
async fn grab(s: &Settings, src: &str, t: f64, (w, h): (u32, u32), fit: bool) -> Result<RgbImage> {
    let shape = if fit { format!("scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2") } else { format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}") };
    let mut c = proc::cmd(&s.ffmpeg_path);
    c.args(["-v", "error", "-ss", &format!("{:.3}", t.max(0.0)), "-i", src, "-frames:v", "1", "-vf"])
        .arg(shape).args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"]);
    let o = proc::run(c, Duration::from_secs(60), "FFmpeg cuplikan").await?;
    RgbImage::from_raw(w, h, o.stdout).context("cuplikan video tidak terbaca")
}

/// Satu momen yang layak jadi thumbnail.
#[derive(Clone, Debug)]
struct Shot {
    src: String,
    /// Detik di media sumber dan di klip.
    t: f64,
    at: f64,
    face: Option<Cam>,
    score: f64,
    /// Lebar dibanding tinggi, kalau sumbernya tegak atau kotak: sudah jadi klip, bukan footage mentah.
    ready: Option<f64>,
}

fn luma(p: &Rgb<u8>) -> f64 {
    0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64
}

/// Ketajaman bagian gambar: rata-rata beda terang antar piksel bertetangga.
fn sharp(img: &RgbImage, c: Cam) -> f64 {
    let (w, h) = (img.width() as f64, img.height() as f64);
    let (x0, y0) = ((c[0] * w).max(0.0) as u32, (c[1] * h).max(0.0) as u32);
    let (x1, y1) = ((((c[0] + c[2]) * w) as u32).min(img.width() - 1), (((c[1] + c[3]) * h) as u32).min(img.height() - 1));
    let (mut sum, mut n) = (0.0, 0.0);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = luma(img.get_pixel(x, y));
            sum += (p - luma(img.get_pixel(x + 1, y))).abs() + (p - luma(img.get_pixel(x, y + 1))).abs();
            n += 1.0;
        }
    }
    if n > 0.0 { sum / n } else { 0.0 }
}

/// Detik yang diperiksa: merata di seluruh klip, tanpa penutup.
fn moments(doc: &Doc, at: Option<f64>, n: usize) -> Vec<(String, f64, f64)> {
    let l: Vec<_> = doc.video.iter().filter(|v| !v.src.is_empty() && v.dur > 0.2).collect();
    let pick = |t: f64| l.iter().find(|v| t >= v.start && t < v.start + v.dur).map(|v| (v.src.clone(), v.inp + (t - v.start) * v.fx.speed.max(0.1), t));
    if let Some(t) = at {
        // Beberapa cuplikan di sekitar detik pilihan, supaya mata yang sedang berkedip bisa dihindari.
        return [0.0, -0.2, 0.2, -0.4, 0.4].iter().filter_map(|d| pick(t + d)).collect();
    }
    let total: f64 = l.iter().map(|v| v.dur).sum();
    (0..n).filter_map(|i| {
        let mut left = total * (i as f64 + 0.5) / n as f64;
        l.iter().find_map(|v| if left < v.dur { Some(v.start + left) } else { left -= v.dur; None }).and_then(pick)
    }).collect()
}

async fn shots(s: &Settings, doc: &Doc, at: Option<f64>) -> Result<Vec<Shot>> {
    let size = (wajah::FRAME.0 as u32, wajah::FRAME.1 as u32);
    let mut ratio = std::collections::HashMap::new();
    for v in doc.video.iter().filter(|v| !v.src.is_empty()) {
        if !ratio.contains_key(&v.src) {
            let r = crate::render::probe(s, Path::new(&v.src)).await.ok().map(|m| m.width as f64 / m.height.max(1) as f64).filter(|r| *r < 1.3);
            ratio.insert(v.src.clone(), r);
        }
    }
    let mut l = vec![];
    // Beberapa cuplikan sekaligus; mencari titiknya di video lebih lama daripada memeriksanya.
    for part in moments(doc, at, 24).chunks(4) {
        let jobs: Vec<_> = part.iter().cloned().map(|m| {
            let (s, fit) = (s.clone(), ratio.get(&m.0).copied().flatten().is_some());
            tokio::spawn(async move { grab(&s, &m.0, m.1, size, fit).await.map(|g| (m, g)) })
        }).collect();
        for j in jobs {
            l.extend(j.await?.ok());
        }
    }
    ensure!(!l.is_empty(), "tidak ada gambar yang bisa diambil dari klip ini");
    tokio::task::spawn_blocking(move || {
        let found = l.iter().map(|x| wajah::faces(x.1.as_raw())).collect::<Result<Vec<_>>>()?;
        // Kalau ada facecam, wajah di tempat lain (tokoh game, benda yang mirip wajah) diabaikan.
        let cam = if at.is_none() && ratio.values().all(Option::is_none) { wajah::settled(&found).map(|c| c.0) } else { None };
        let inside = |f: &wajah::Face| cam.is_none_or(|c| {
            let (x, y) = (f.at[0] + f.at[2] / 2.0, f.at[1] + f.at[3] / 2.0);
            x > c[0] && x < c[0] + c[2] && y > c[1] && y < c[1] + c[3]
        });
        let last = l.iter().map(|x| x.0.2).fold(0.0, f64::max).max(0.1);
        let mut out: Vec<Shot> = l.into_iter().zip(found).map(|(((src, t, clip), img), f)| {
            let face = f.into_iter().filter(|f| f.score > 0.75 && inside(f)).max_by(|a, b| (a.at[2] * a.at[3]).total_cmp(&(b.at[2] * b.at[3])));
            let score = match &face {
                Some(f) => 1.0 + f.score as f64 + (f.at[3] * 2.0).min(1.0) + (sharp(&img, f.at) / 20.0).min(1.0),
                None => (sharp(&img, [0.1, 0.1, 0.8, 0.8]) / 40.0).min(0.9),
            };
            // Reaksi biasanya di paruh akhir.
            let ready = ratio.get(&src).copied().flatten();
            // Pinggiran hitamnya dibuang dari hitungan letak wajah.
            let part = ready.map_or(1.0, |r| r * size.1 as f64 / size.0 as f64);
            let face = face.map(|f| [(f.at[0] - (1.0 - part) / 2.0) / part, f.at[1], f.at[2] / part, f.at[3]]);
            Shot { src, t, at: clip, face, score: score + 0.3 * clip / last, ready }
        }).collect();
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        Ok(out)
    }).await?
}

/// Potongan orang: gambar tembus pandang dan sisi yang terpotong tepi layar.
struct Person {
    img: RgbaImage,
    /// Orangnya menempel di tepi kiri / kanan potongan.
    left: bool,
    right: bool,
}

fn person(path: &Path, full: &RgbImage, face: Cam) -> Result<Option<Person>> {
    let (w, h) = (full.width() as f64, full.height() as f64);
    let (fw, fh) = (face[2] * w, face[3] * h);
    let (cx, top) = ((face[0] + face[2] / 2.0) * w, face[1] * h);
    // Kepala sampai dada; kira-kira bujur sangkar seperti yang disukai modelnya.
    let half = fw * 1.55;
    let (x0, x1) = ((cx - half).max(0.0), (cx + half).min(w));
    let (y0, y1) = ((top - fh * 0.75).max(0.0), (top + fh * 2.05).min(h));
    let crop = imageops::crop_imm(full, x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32).to_image();
    let a = matte(path, &crop)?;
    let (cw, ch) = crop.dimensions();
    let at = |x: u32, y: u32| a[(y * cw + x) as usize];
    // Hanya dipakai kalau wajahnya memang ikut terpotong dan latarnya memang hilang.
    let (fx0, fy0) = ((face[0] * w - x0 + fw * 0.2) as u32, (top - y0 + fh * 0.2) as u32);
    let (mut sum, mut n) = (0.0, 0.0);
    for y in fy0..(fy0 + (fh * 0.6) as u32).min(ch) {
        for x in fx0..(fx0 + (fw * 0.6) as u32).min(cw) {
            sum += at(x, y) as f64;
            n += 1.0;
        }
    }
    let all = a.iter().map(|x| *x as f64).sum::<f64>() / a.len() as f64;
    if n == 0.0 || sum / n < 0.8 || !(0.12..0.93).contains(&all) {
        return Ok(None);
    }
    let mut keep = connected(&a, cw as usize, ch as usize, (fx0 + (fw * 0.3) as u32) as usize, (fy0 + (fh * 0.3) as u32) as usize);
    keep.iter_mut().zip(&a).for_each(|(k, a)| *k *= a);
    let img = RgbaImage::from_fn(cw, ch, |x, y| {
        let p = crop.get_pixel(x, y);
        Rgba([p[0], p[1], p[2], (keep[(y * cw + x) as usize] * 255.0) as u8])
    });
    // Bagian bawah yang bolong (baju segelap ruangan) dibuang sampai baris yang utuh.
    let count = |y: u32| (0..cw).filter(|x| img.get_pixel(*x, y)[3] > 128).count();
    let rows: Vec<usize> = (0..ch).map(count).collect();
    let wide = rows[(ch * 7 / 10) as usize..].iter().copied().max().unwrap_or(0) as f64 * 0.93;
    let floor = (ch * 78 / 100..ch).rev().find(|y| rows[*y as usize] as f64 >= wide).unwrap_or(ch - 1);
    let img = imageops::crop_imm(&img, 0, 0, cw, floor + 1).to_image();
    // Buang ruang kosong di sekelilingnya.
    let solid: Vec<(u32, u32)> = img.enumerate_pixels().filter(|p| p.2[3] > 40).map(|p| (p.0, p.1)).collect();
    let (l, r) = (solid.iter().map(|p| p.0).min().unwrap_or(0), solid.iter().map(|p| p.0).max().unwrap_or(cw - 1));
    let (t, b) = (solid.iter().map(|p| p.1).min().unwrap_or(0), solid.iter().map(|p| p.1).max().unwrap_or(floor));
    Ok(Some(Person { img: imageops::crop_imm(&img, l, t, r - l + 1, b - t + 1).to_image(), left: l <= 2, right: r + 3 >= cw }))
}

/// Hanya bagian yang menyambung ke wajah. Bentuknya dikikis dulu supaya sisa kursi atau kabel yang
/// menempel lewat sambungan tipis ikut lepas, lalu dikembalikan ke ukuran semula.
fn connected(a: &[f32], w: usize, h: usize, x: usize, y: usize) -> Vec<f32> {
    let thin = w as f32 * 0.03;
    let hole: Vec<f32> = a.iter().map(|a| 1.0 - a).collect();
    let deep = distance(&hole, w, h);
    let mut core = vec![0.0f32; a.len()];
    let mut todo = vec![(x.min(w - 1), y.min(h - 1))];
    while let Some((x, y)) = todo.pop() {
        let i = y * w + x;
        if core[i] > 0.0 || deep[i] < thin {
            continue;
        }
        core[i] = 1.0;
        if x > 0 { todo.push((x - 1, y)) }
        if y > 0 { todo.push((x, y - 1)) }
        if x + 1 < w { todo.push((x + 1, y)) }
        if y + 1 < h { todo.push((x, y + 1)) }
    }
    distance(&core, w, h).iter().map(|d| (thin * 1.25 + 1.0 - d).clamp(0.0, 1.0)).collect()
}

/// Lebih kontras dan berwarna, supaya tetap terbaca di ukuran kecil.
fn punch(p: [u8; 3], contrast: f32, color: f32) -> [u8; 3] {
    let l = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    p.map(|c| (((l + (c as f32 - l) * color) - 128.0) * contrast + 128.0).clamp(0.0, 255.0) as u8)
}

fn backdrop(full: &RgbImage, (w, h): (u32, u32), soft: bool) -> RgbaImage {
    let k = (w as f64 / full.width() as f64).max(h as f64 / full.height() as f64);
    let (cw, ch) = ((w as f64 / k) as u32, (h as f64 / k) as u32);
    let crop = imageops::crop_imm(full, (full.width() - cw) / 2, (full.height() - ch) / 2, cw, ch).to_image();
    let img = if soft {
        // Dikaburkan di ukuran kecil: jauh lebih cepat dan hasilnya sama.
        let s = imageops::blur(&imageops::resize(&crop, w / 4, h / 4, FilterType::Triangle), 2.2);
        imageops::resize(&s, w, h, FilterType::CatmullRom)
    } else {
        imageops::resize(&crop, w, h, FilterType::Lanczos3)
    };
    let (mx, my) = (w as f32 / 2.0, h as f32 / 2.0);
    RgbaImage::from_fn(w, h, |x, y| {
        let p = punch(img.get_pixel(x, y).0, 1.08, 1.35);
        let d = (((x as f32 - mx) / mx).powi(2) + ((y as f32 - my) / my).powi(2)) / 2.0;
        let dark = (if soft { 0.78 } else { 1.0 }) * (1.0 - 0.45 * d);
        Rgba([(p[0] as f32 * dark) as u8, (p[1] as f32 * dark) as u8, (p[2] as f32 * dark) as u8, 255])
    })
}

/// Jarak ke bentuk terdekat (chamfer dua arah), untuk garis tepi yang rata.
fn distance(a: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut d: Vec<f32> = a.iter().map(|a| if *a > 0.5 { 0.0 } else { 1e6 }).collect();
    const S: f32 = 1.4;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 { v = v.min(d[i - 1] + 1.0) }
            if y > 0 {
                v = v.min(d[i - w] + 1.0);
                if x > 0 { v = v.min(d[i - w - 1] + S) }
                if x + 1 < w { v = v.min(d[i - w + 1] + S) }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w { v = v.min(d[i + 1] + 1.0) }
            if y + 1 < h {
                v = v.min(d[i + w] + 1.0);
                if x + 1 < w { v = v.min(d[i + w + 1] + S) }
                if x > 0 { v = v.min(d[i + w - 1] + S) }
            }
            d[i] = v;
        }
    }
    d
}

fn blend(p: &mut Rgba<u8>, c: [u8; 3], a: f32) {
    for (o, n) in p.0.iter_mut().zip(c) {
        *o = (*o as f32 * (1.0 - a) + n as f32 * a).round() as u8;
    }
}

/// Tempel orangnya dengan garis tepi putih dan bayangan lembut.
fn paste(canvas: &mut RgbaImage, who: &RgbaImage, x: i64, y: i64, line: f32) {
    let (w, h) = (canvas.width() as usize, canvas.height() as usize);
    let mut a = vec![0.0f32; w * h];
    for (px, py, p) in who.enumerate_pixels() {
        let (cx, cy) = (x + px as i64, y + py as i64);
        if (0..w as i64).contains(&cx) && (0..h as i64).contains(&cy) {
            a[cy as usize * w + cx as usize] = p[3] as f32 / 255.0;
        }
    }
    let d = distance(&a, w, h);
    for (i, p) in canvas.pixels_mut().enumerate() {
        let shade = (1.0 - (d[i] - line) / (line * 4.0)).clamp(0.0, 1.0);
        blend(p, [0, 0, 0], shade * shade * 0.55);
        blend(p, [255, 255, 255], (line + 0.5 - d[i]).clamp(0.0, 1.0));
        if a[i] > 0.0 {
            let (sx, sy) = ((i % w) as i64 - x, (i / w) as i64 - y);
            let s = who.get_pixel(sx as u32, sy as u32);
            blend(p, punch([s[0], s[1], s[2]], 1.1, 1.18), a[i]);
        }
    }
}

struct Pen(PathBuilder, f32, f32, f32);

impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.0.move_to(self.1 + x * self.3, self.2 - y * self.3) }
    fn line_to(&mut self, x: f32, y: f32) { self.0.line_to(self.1 + x * self.3, self.2 - y * self.3) }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.0.quad_to(self.1 + a * self.3, self.2 - b * self.3, self.1 + x * self.3, self.2 - y * self.3) }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(self.1 + a * self.3, self.2 - b * self.3, self.1 + c * self.3, self.2 - d * self.3, self.1 + x * self.3, self.2 - y * self.3)
    }
    fn close(&mut self) { self.0.close() }
}

/// Teks sebesar mungkin di kotak `[x, y, w, h]`, sedikit miring, satu kata disorot.
fn write(canvas: &mut RgbaImage, text: &str, b: [f32; 4], accent: [u8; 3]) -> Result<()> {
    let face = ttf_parser::Face::parse(FONT, 0).map_err(|_| anyhow::anyhow!("font thumbnail tidak terbaca"))?;
    let em = face.units_per_em() as f32;
    let up = text.to_uppercase();
    let words: Vec<&str> = up.split_whitespace().collect();
    let hot = letters::keyword(text);
    let long = |w: &str| w.chars().filter_map(|c| face.glyph_hor_advance(face.glyph_index(c)?)).map(f32::from).sum::<f32>() / em;
    let gap = 0.24;
    // Coba 1–4 baris, pakai susunan yang hurufnya paling besar.
    let mut best: (f32, Vec<Vec<usize>>) = (0.0, vec![]);
    let widths: Vec<f32> = words.iter().map(|w| long(w)).collect();
    let all: f32 = widths.iter().sum::<f32>() + gap * (words.len().max(1) - 1) as f32;
    for n in 1..=words.len().min(4) {
        for loose in [1.0f32, 1.15, 1.35] {
            let (mut rows, mut now) = (vec![vec![]], 0.0);
            for (i, w) in widths.iter().enumerate() {
                if now > 0.0 && now + gap + w > all / n as f32 * loose && rows.len() < n {
                    rows.push(vec![]);
                    now = 0.0;
                }
                now += w + if now > 0.0 { gap } else { 0.0 };
                rows.last_mut().unwrap().push(i);
            }
            let wide = rows.iter().map(|r| r.iter().map(|i| widths[*i]).sum::<f32>() + gap * (r.len() - 1) as f32).fold(0.0, f32::max);
            let size = (b[2] / (wide + 0.16)).min(b[3] / (rows.len() as f32 * 0.98 + 0.1));
            if size > best.0 {
                best = (size, rows);
            }
        }
    }
    let (size, rows) = (best.0.min(b[3] * 0.5), best.1);
    let mut pm = Pixmap::new(canvas.width(), canvas.height()).context("kanvas teks")?;
    let turn = Transform::from_rotate_at(-3.0, b[0] + b[2] / 2.0, b[1] + b[3] / 2.0);
    let step = size * 0.98;
    let mut y = b[1] + (b[3] - step * rows.len() as f32) / 2.0 + size * 0.84;
    let mut paths = vec![];
    for r in &rows {
        let wide = (r.iter().map(|i| widths[*i]).sum::<f32>() + gap * (r.len() - 1) as f32) * size;
        let mut x = b[0] + (b[2] - wide) / 2.0;
        for i in r {
            let mut pen = Pen(PathBuilder::new(), x, y, size / em);
            for c in words[*i].chars() {
                let Some(g) = face.glyph_index(c) else { continue };
                face.outline_glyph(g, &mut pen);
                pen.1 += face.glyph_hor_advance(g).unwrap_or(0) as f32 * size / em;
            }
            x = pen.1 + gap * size;
            if let Some(p) = pen.0.finish() {
                paths.push((p, Some(*i) == hot));
            }
        }
        y += step;
    }
    let ink = |c: [u8; 3]| { let mut p = Paint { anti_alias: true, ..Default::default() }; p.set_color_rgba8(c[0], c[1], c[2], 255); p };
    let edge = |w: f32| Stroke { width: w, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Default::default() };
    // Bayangan keras, garis tepi hitam, lalu isinya.
    for (p, _) in &paths {
        pm.stroke_path(p, &ink([0, 0, 0]), &edge(size * 0.17), turn.post_translate(size * 0.045, size * 0.06), None);
    }
    for (p, _) in &paths {
        pm.stroke_path(p, &ink([0, 0, 0]), &edge(size * 0.17), turn, None);
    }
    for (p, hot) in &paths {
        pm.fill_path(p, &ink(if *hot { accent } else { [255, 255, 255] }), FillRule::Winding, turn, None);
    }
    for (p, t) in canvas.pixels_mut().zip(pm.pixels()) {
        let c = t.demultiply();
        blend(p, [c.red(), c.green(), c.blue()], c.alpha() as f32 / 255.0);
    }
    Ok(())
}

/// Susun satu thumbnail. `None` untuk orang = cuplikannya dipakai apa adanya.
fn compose(full: &RgbImage, who: Option<&Person>, face: Option<Cam>, text: &str, accent: [u8; 3], (w, h): (u32, u32)) -> Result<RgbaImage> {
    let (cw, ch) = (w as f32, h as f32);
    let mut c = backdrop(full, (w, h), who.is_some());
    let tall = h > w;
    let Some(p) = who else {
        if !text.is_empty() {
            // Teks di sisi yang tidak ada wajahnya.
            let low = face.is_some_and(|f| f[1] + f[3] / 2.0 < 0.5);
            write(&mut c, text, [cw * 0.05, if low { ch * 0.6 } else { ch * 0.05 }, cw * 0.9, ch * 0.34], accent)?;
        }
        return Ok(c);
    };
    let (iw, ih) = (p.img.width() as f32, p.img.height() as f32);
    let (mw, mh) = if tall { (cw * 0.98, ch * 0.6) } else { (cw * if text.is_empty() { 0.8 } else { 0.57 }, ch * 0.97) };
    let k = (mw / iw).min(mh / ih);
    let (nw, nh) = ((iw * k) as u32, (ih * k) as u32);
    let img = imageops::resize(&p.img, nw, nh, FilterType::Lanczos3);
    let img = imageops::unsharpen(&img, 1.4, 2);
    // Sisi yang terpotong ditempel ke tepi layar supaya potongannya tidak kelihatan.
    let on_right = if p.right != p.left { p.right } else { face.is_none_or(|f| f[0] + f[2] / 2.0 >= 0.5) };
    let edge = if on_right { p.right } else { p.left };
    let pad = if edge { 0 } else { (cw * 0.02) as i64 };
    let x = if p.right != p.left || !(tall || text.is_empty()) { if on_right { w as i64 - nw as i64 - pad } else { pad } } else { (w as i64 - nw as i64) / 2 };
    paste(&mut c, &img, x, h as i64 - nh as i64, ch.min(cw) * 0.011);
    if !text.is_empty() {
        let b = if tall { [cw * 0.05, ch * 0.05, cw * 0.9, ch * 0.32] } else {
            // Sedikit boleh menyentuh bahu, tidak sampai wajah.
            let room = cw - nw as f32 - cw * 0.03;
            [if on_right { cw * 0.025 } else { cw - room }, ch * 0.07, room, ch * 0.86]
        };
        write(&mut c, text, b, accent)?;
    }
    Ok(c)
}

/// Teks thumbnail yang pendek: paling banyak enam kata, berhenti di jeda kalimat.
pub fn short(t: &str) -> String {
    let t = t.split([',', '—', '|', ';']).map(str::trim).find(|x| x.split_whitespace().count() > 1).unwrap_or(t.trim());
    let mut l: Vec<&str> = t.split_whitespace().take(6).collect();
    let cut = t.split_whitespace().count() > l.len();
    while cut && l.len() > 2 && l.last().is_some_and(|w| ["di", "ke", "dan", "yang", "dari", "sama", "pakai", "buat", "demi", "untuk", "itu", "ini"].contains(&w.to_lowercase().as_str())) {
        l.pop();
    }
    l.join(" ")
}

/// Unduh modelnya sekali, lalu pakai yang tersimpan.
pub async fn ready() -> Result<PathBuf> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _turn = TURN.lock().await;
    let p = model();
    if !p.exists() {
        crate::tools::install_model(MODEL_URL, MODEL_SHA, &p).await.context("model pemotong orang belum bisa diunduh")?;
    }
    Ok(p)
}

/// Hapus latar satu foto: kepekatannya dikalikan dengan bentuk orangnya.
pub fn cutout(path: &Path, img: &mut RgbaImage) -> Result<()> {
    let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
    let a = matte(path, &rgb)?;
    ensure!(a.iter().any(|a| *a > 0.5), "tidak ada orang yang terlihat di foto ini");
    for (p, a) in img.pixels_mut().zip(a) {
        p[3] = (p[3] as f32 * a) as u8;
    }
    Ok(())
}

pub struct Ask {
    /// Detik di klip; kosong = dicarikan.
    pub at: Option<f64>,
    pub text: String,
    pub size: (u32, u32),
    pub count: usize,
}

/// Buat beberapa pilihan thumbnail di `dir`, yang terbaik di depan.
pub async fn make(s: &Settings, doc: &Doc, dir: &Path, ask: &Ask, model: Option<PathBuf>) -> Result<Vec<Value>> {
    let all = shots(s, doc, ask.at).await?;
    // Pilihan yang berbeda diambil dari momen yang berjauhan.
    let apart = if ask.at.is_some() { 0.0 } else { (doc.duration() / 8.0).max(1.0) };
    let mut pick: Vec<&Shot> = vec![];
    for x in &all {
        if pick.len() < ask.count && pick.iter().all(|p| (p.at - x.at).abs() >= apart) {
            pick.push(x);
        }
        if ask.at.is_some() {
            break;
        }
    }
    std::fs::create_dir_all(dir)?;
    // Buatan lama untuk video lepas dibuang setelah sehari; post menyimpan salinannya sendiri.
    if dir == crate::paths::data_dir().join("thumbnail") {
        let old = |e: &std::fs::DirEntry| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > Duration::from_secs(86400)));
        std::fs::read_dir(dir)?.flatten().filter(old).for_each(|e| { let _ = std::fs::remove_file(e.path()); });
    }
    let stamp = chrono::Utc::now().timestamp_millis();
    let mut out = vec![];
    for (i, x) in pick.into_iter().enumerate() {
        let full = grab(s, &x.src, x.t, x.ready.map_or(FULL, |r| (1080, (1080.0 / r) as u32)), false).await?;
        // Klip yang sudah jadi punya beberapa panel dan teks sendiri, jadi orangnya tidak dipotong.
        let model = if x.ready.is_some() { None } else { model.clone() };
        let (face, text, size, accent, model) = (x.face, ask.text.clone(), ask.size, ACCENTS[i % 3], model);
        let file = dir.join(format!("thumbnail-{stamp}-{}.jpg", i + 1));
        let to = file.clone();
        let cut = tokio::task::spawn_blocking(move || -> Result<bool> {
            let who = match (&model, face) { (Some(m), Some(f)) => person(m, &full, f)?, _ => None };
            let img = compose(&full, who.as_ref(), face, &text, accent, size)?;
            let mut b = vec![];
            for q in [92, 80, 65] {
                b.clear();
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, q).encode_image(&image::DynamicImage::ImageRgba8(img.clone()).to_rgb8())?;
                if b.len() < 1_900_000 { break }
            }
            std::fs::write(to, b)?;
            Ok(who.is_some())
        }).await??;
        out.push(json!({"path":file,"at":(x.at * 10.0).round() / 10.0,"cutout":cut,"face":x.face.is_some(),"text":ask.text}));
    }
    // Yang orangnya berhasil dipotong selalu di depan.
    out.sort_by_key(|x| x["cutout"] != json!(true));
    if out.is_empty() {
        bail!("thumbnail belum bisa dibuat");
    }
    Ok(out)
}

/// Catat pilihannya di klip dan pasang yang pertama. Gambar buatan sebelumnya dibuang.
pub fn save(db: &Db, clip: i64, list: &[Value]) -> Result<()> {
    let old = db.conn.query_row("SELECT json_extract(plan_json,'$.thumbnails') FROM clips WHERE id=?1", [clip], |r| r.get::<_, Option<String>>(0)).context("klip tidak ditemukan")?;
    db.conn.execute(
        "UPDATE clips SET plan_json=json_set(COALESCE(plan_json,'{}'),'$.thumbnails',json(?2),'$.thumbnail',?3) WHERE id=?1",
        rusqlite::params![clip, json!(list).to_string(), list.first().and_then(|x| x["path"].as_str())],
    )?;
    for x in old.and_then(|o| serde_json::from_str::<Vec<Value>>(&o).ok()).unwrap_or_default() {
        if let Some(p) = x["path"].as_str().filter(|p| !list.iter().any(|n| n["path"] == *p)) {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}

/// Pasang satu pilihan ke klip; kosong = tanpa thumbnail.
pub fn choose(db: &Db, clip: i64, path: &str) -> Result<()> {
    ensure!(path.is_empty() || Path::new(path).is_file(), "gambarnya tidak ditemukan");
    let n = db.conn.execute(
        "UPDATE clips SET plan_json=json_set(COALESCE(plan_json,'{}'),'$.thumbnail',?2) WHERE id=?1 AND kind<>'post'",
        rusqlite::params![clip, Some(path).filter(|p| !p.is_empty())],
    )?;
    ensure!(n == 1, "klip tidak ditemukan");
    Ok(())
}

/// Buat untuk klip (`id`) atau berkas video (`path`). Untuk klip, yang pertama langsung dipasang.
pub async fn run(db: &Mutex<Db>, s: &Settings, a: &Value) -> Result<Value> {
    let clip = a["id"].as_i64();
    let (file, text, doc) = match clip {
        Some(id) => {
            let db = db.lock().unwrap();
            let c = db.clip(id)?.context("klip tidak ditemukan")?;
            let plan: Value = c.plan_json.as_deref().and_then(|p| serde_json::from_str(p).ok()).unwrap_or_default();
            (c.output_path.context("klip ini belum punya video")?, words(s, plan["hook"].as_str(), c.title.as_deref()), db.clip_doc(id)?)
        }
        None => (crate::engine::local_path(a["path"].as_str().unwrap_or("")).to_string_lossy().into_owned(), String::new(), None),
    };
    let m = crate::render::probe(s, Path::new(&file)).await.context("videonya tidak bisa dibaca")?;
    let doc = match doc.filter(|d| d.video.iter().any(|v| Path::new(&v.src).is_file())) {
        Some(d) => d,
        None => {
            let mut d = Doc::default();
            d.push_video(VideoItem::new(file, m.duration, m.duration, Look::Cover, m.audio_codec.is_some()));
            d
        }
    };
    let wide = a["wide"].as_bool().unwrap_or_else(|| crate::upload::regular(&m));
    let ask = Ask {
        at: a["at"].as_f64().filter(|t| t.is_finite() && *t >= 0.0),
        text: a["text"].as_str().map_or(text, |t| t.split_whitespace().take(8).collect::<Vec<_>>().join(" ").chars().take(60).collect()),
        size: size(wide),
        count: a["count"].as_u64().unwrap_or(3).clamp(1, 4) as usize,
    };
    let dir = clip.map_or_else(|| crate::paths::data_dir().join("thumbnail"), |id| crate::pipeline::clip_dir(s, id).join("thumbnail"));
    let (net, note) = match ready().await {
        Ok(p) => (Some(p), None),
        Err(e) => (None, Some(format!("Orangnya belum dipotong: {e:#}"))),
    };
    let list = make(s, &doc, &dir, &ask, net).await?;
    if let Some(id) = clip {
        save(&db.lock().unwrap(), id, &list)?;
    }
    Ok(json!({"images":list,"text":ask.text,"wide":wide,"note":note}))
}

/// Teks bawaan ditulis AI (hook atau judulnya). Mode tanpa AI: gambarnya saja.
fn words(s: &Settings, hook: Option<&str>, title: Option<&str>) -> String {
    match hook.filter(|h| !h.trim().is_empty()) {
        Some(h) => short(h),
        None if s.ai_planner => short(title.unwrap_or("")),
        None => String::new(),
    }
}

/// Mendatar untuk video biasa, tegak untuk Shorts.
fn size(wide: bool) -> (u32, u32) {
    if wide { (1280, 720) } else { (1080, 1920) }
}

/// Dipakai automation sesudah videonya selesai dirender. Kegagalannya tidak membatalkan videonya.
pub async fn auto(ctx: &crate::pipeline::Ctx, cy: &str, clip: i64, doc: &Doc, hook: &str, title: &str, wide: bool) -> Option<Vec<Value>> {
    let s = &ctx.settings;
    ctx.say(cy, "cek", "info", "Membuat thumbnail dari momen dengan ekspresi paling jelas");
    let net = match ready().await {
        Ok(p) => Some(p),
        Err(e) => {
            ctx.say(cy, "cek", "info", format!("{e:#}. Thumbnail dibuat tanpa memotong orangnya"));
            None
        }
    };
    let ask = Ask { at: None, text: words(s, Some(hook), Some(title)), size: size(wide), count: 3 };
    match make(s, doc, &crate::pipeline::clip_dir(s, clip).join("thumbnail"), &ask, net).await {
        Ok(l) => {
            ctx.say(cy, "cek", "ok", format!("{} pilihan thumbnail siap", l.len()));
            Some(l)
        }
        Err(e) => {
            ctx.say(cy, "cek", "info", format!("Thumbnail belum jadi: {e:#}"));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_short_and_ends_on_a_real_word() {
        assert_eq!(short("Windah nerobos macet Bandung pakai buldoser, kirain bakal OP"), "Windah nerobos macet Bandung pakai buldoser");
        assert_eq!(short("Kucing hitam ini jangan sampai di sana lagi"), "Kucing hitam ini jangan sampai");
        assert_eq!(short("Kok balik lagi?"), "Kok balik lagi?");
    }

    #[test]
    fn choices_are_saved_replaced_and_cleared() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(&d.path().join("a.db")).unwrap();
        db.conn.execute("INSERT INTO clips(id,kind,status,plan_json,created_at,updated_at) VALUES(1,'auto','ready','{\"hook\":\"h\"}','x','x')", []).unwrap();
        let pic = |n: &str| { let p = d.path().join(n); std::fs::write(&p, "x").unwrap(); json!({"path":p}) };
        let get = |k: &str| db.conn.query_row(&format!("SELECT json_extract(plan_json,'$.{k}') FROM clips"), [], |r| r.get::<_, Option<String>>(0)).unwrap();
        save(&db, 1, &[pic("1.jpg"), pic("2.jpg")]).unwrap();
        assert!(get("thumbnail").unwrap().ends_with("1.jpg") && get("hook").as_deref() == Some("h"));
        choose(&db, 1, d.path().join("2.jpg").to_str().unwrap()).unwrap();
        assert!(get("thumbnail").unwrap().ends_with("2.jpg"));
        assert!(choose(&db, 1, "/tidak/ada.jpg").is_err() && choose(&db, 9, "").is_err());
        save(&db, 1, &[pic("3.jpg")]).unwrap();
        assert!(!d.path().join("1.jpg").exists() && d.path().join("3.jpg").exists());
        choose(&db, 1, "").unwrap();
        assert!(get("thumbnail").is_none());
    }

    #[test]
    fn person_and_text_fit_both_shapes() {
        let full = RgbImage::from_pixel(1920, 1080, Rgb([40, 90, 160]));
        let who = Person { img: RgbaImage::from_fn(300, 360, |x, y| Rgba([200, 150, 120, if (x as i32 - 150).pow(2) + (y as i32 - 180).pow(2) < 20000 || y > 200 { 255 } else { 0 }])), left: false, right: true };
        for size in [(1280, 720), (1080, 1920)] {
            let c = compose(&full, Some(&who), Some([0.8, 0.6, 0.1, 0.2]), "Kok balik ke sini lagi?", ACCENTS[0], size).unwrap();
            assert_eq!(c.dimensions(), size);
            assert!(c.pixels().any(|p| p.0 == [255, 214, 10, 255]) && c.pixels().any(|p| p.0 == [255, 255, 255, 255]));
            // Teks tidak menyentuh tepi layar.
            assert!((0..size.1).all(|y| c.get_pixel(0, y).0 != [255, 255, 255, 255]));
        }
    }

    /// Lihat hasilnya: OPENKLIP_UJI_VIDEO=berkas:detik,… OPENKLIP_UJI_MODEL=modnet.onnx OPENKLIP_UJI_SIMPAN=folder.
    #[tokio::test]
    #[ignore]
    async fn samples() {
        let e = |k: &str| std::env::var(k).unwrap();
        let s = Settings::default();
        for (i, v) in e("OPENKLIP_UJI_VIDEO").split(',').enumerate() {
            let (p, text) = v.split_once('=').unwrap();
            let long = crate::render::probe(&s, Path::new(p)).await.unwrap().duration;
            let mut doc = Doc::default();
            doc.video.push(serde_json::from_value(json!({"id":1,"src":p,"start":0.0,"dur":long,"inp":0.0,"src_dur":long,"look":"cover","zoom":1.0,"push_in":false,"gain_db":0.0,"muted":false,"has_audio":true})).unwrap());
            for (k, size) in [(1280, 720), (1080, 1920)].into_iter().enumerate() {
                if k > 0 && i > 0 { continue }
                let t = std::time::Instant::now();
                let r = make(&s, &doc, &Path::new(&e("OPENKLIP_UJI_SIMPAN")).join(format!("{i}-{k}")), &Ask { at: None, text: short(text), size, count: 3 }, Some(e("OPENKLIP_UJI_MODEL").into())).await.unwrap();
                println!("{p} {:.1?} {}", t.elapsed(), json!(r));
            }
        }
    }
}
