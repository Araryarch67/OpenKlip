//! Pengolahan foto untuk editor foto: potong, warna, tampilan cepat, hapus latar polos, hapus objek,
//! dan ekspor PNG/JPG/WebP/PDF/GIF. Tata letak layer digambar QML; piksel foto diolah di sini.

use crate::config::Settings;
use crate::proc;
use anyhow::{Context, Result, bail};
use image::{DynamicImage, ImageDecoder, ImageReader, Rgba, RgbaImage, imageops};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Adjust {
    pub crop: [f64; 4],
    pub rotate: u32,
    pub flip_h: bool,
    pub flip_v: bool,
    // -100…100
    pub brightness: f64,
    pub exposure: f64,
    pub contrast: f64,
    pub highlights: f64,
    pub shadows: f64,
    pub temperature: f64,
    pub tint: f64,
    pub vibrance: f64,
    pub saturation: f64,
    pub hue: f64,
    // 0…100
    pub blur: f64,
    pub sharpen: f64,
    pub grain: f64,
    pub vignette: f64,
    pub look: String,
    /// Hapus latar polos dengan toleransi 0–100; 0 = mati.
    pub cutout: f64,
    /// Hapus latar di belakang orang.
    pub person: bool,
    /// Kuas hapus objek: (x, y, jari-jari) relatif terhadap lebar foto asli.
    pub erase: Vec<[f64; 3]>,
}

pub const LOOKS: &[(&str, &str)] = &[("tajam", "Tajam"), ("hangat", "Hangat"), ("dingin", "Dingin"), ("mono", "Mono"), ("pudar", "Pudar"), ("cerah", "Cerah"), ("sepia", "Sepia")];

fn preset(a: &Adjust) -> Adjust {
    let mut a = a.clone();
    let mut add = |c: f64, t: f64, s: f64, sh: f64, b: f64| {
        a.contrast += c;
        a.temperature += t;
        a.saturation += s;
        a.sharpen += sh;
        a.brightness += b;
    };
    match a.look.as_str() {
        "tajam" => add(14.0, 0.0, 8.0, 40.0, 0.0),
        "hangat" => add(4.0, 28.0, 6.0, 0.0, 2.0),
        "dingin" => add(4.0, -28.0, 0.0, 0.0, 0.0),
        "mono" => add(12.0, 0.0, -100.0, 0.0, 0.0),
        "pudar" => add(-24.0, 6.0, -22.0, 0.0, 8.0),
        "cerah" => add(8.0, 0.0, 34.0, 0.0, 4.0),
        "sepia" => add(4.0, 0.0, -100.0, 0.0, 0.0),
        _ => {}
    }
    a
}

pub fn load(path: &Path) -> Result<RgbaImage> {
    let mut d = ImageReader::open(path)?.with_guessed_format()?.into_decoder().context("format foto tidak didukung")?;
    let o = d.orientation()?;
    let mut i = DynamicImage::from_decoder(d)?;
    i.apply_orientation(o);
    Ok(i.into_rgba8())
}

fn lum(p: [f32; 3]) -> f32 {
    p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722
}

fn hue_matrix(deg: f64) -> [[f32; 3]; 3] {
    let (s, c) = (deg.to_radians().sin() as f32, deg.to_radians().cos() as f32);
    let l = [0.213, 0.715, 0.072];
    let sm = [[-0.213, -0.715, 0.928], [0.143, 0.140, -0.283], [-0.787, 0.715, 0.072]];
    let mut m = [[0.0; 3]; 3];
    for r in 0..3 {
        for k in 0..3 {
            let id = if r == k { 1.0 } else { 0.0 };
            m[r][k] = l[k] + c * (id - l[k]) + s * sm[r][k];
        }
    }
    m
}

pub fn apply(mut img: RgbaImage, a: &Adjust) -> RgbaImage {
    if !a.erase.is_empty() {
        heal(&mut img, &a.erase);
    }
    let c = a.crop.map(|x| x.clamp(0.0, 0.95));
    if c.iter().any(|x| *x > 0.0) {
        let (w, h) = (img.width() as f64, img.height() as f64);
        let (x, y) = ((w * c[0]) as u32, (h * c[1]) as u32);
        let (cw, ch) = ((w * (1.0 - c[0] - c[2])).max(1.0) as u32, (h * (1.0 - c[1] - c[3])).max(1.0) as u32);
        img = imageops::crop_imm(&img, x, y, cw, ch).to_image();
    }
    img = match a.rotate {
        90 => imageops::rotate90(&img),
        180 => imageops::rotate180(&img),
        270 => imageops::rotate270(&img),
        _ => img,
    };
    if a.flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if a.flip_v {
        imageops::flip_vertical_in_place(&mut img);
    }
    if a.cutout > 0.0 {
        cutout(&mut img, a.cutout);
    }
    let a = preset(a);
    let n = |x: f64| (x / 100.0) as f32;
    let gain = 2f32.powf(n(a.exposure) * 1.5);
    let (br, con) = (n(a.brightness) * 0.35, 1.0 + n(a.contrast) * if a.contrast > 0.0 { 0.9 } else { 0.7 });
    let (hi, sh, te, ti, vib) = (n(a.highlights) * 0.4, n(a.shadows) * 0.4, n(a.temperature) * 0.18, n(a.tint) * 0.12, n(a.vibrance));
    let sat = (1.0 + n(a.saturation) * if a.saturation > 0.0 { 1.3 } else { 1.0 }).max(0.0);
    let hue = (a.hue != 0.0).then(|| hue_matrix(a.hue * 1.8));
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (vig, grain) = (n(a.vignette), n(a.grain) * 0.18);
    let mut seed = 0x9e37_79b9u32;
    for (x, y, px) in img.enumerate_pixels_mut() {
        let mut p = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0].map(|v| v * gain + br);
        let l = lum(p).clamp(0.0, 1.0);
        let tone = hi * l * l + sh * (1.0 - l) * (1.0 - l);
        p = p.map(|v| (v + tone - 0.5) * con + 0.5);
        p[0] += te + ti * 0.5;
        p[1] -= ti;
        p[2] += -te + ti * 0.5;
        if let Some(m) = &hue {
            p = [0, 1, 2].map(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2]);
        }
        let l = lum(p);
        let spread = p.iter().fold(0f32, |m, v| m.max(*v)) - p.iter().fold(1f32, |m, v| m.min(*v));
        let k = sat * (1.0 + vib * (1.0 - spread.clamp(0.0, 1.0)));
        p = p.map(|v| l + (v - l) * k);
        if a.look == "sepia" {
            p = [l * 1.07 + 0.03, l * 0.9 + 0.01, l * 0.68];
        }
        if vig > 0.0 {
            let (dx, dy) = (x as f32 / w - 0.5, y as f32 / h - 0.5);
            let d = ((dx * dx + dy * dy).sqrt() / 0.707 - 0.35).max(0.0) / 0.65;
            p = p.map(|v| v * (1.0 - vig * d * d));
        }
        if grain > 0.0 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let g = (seed as f32 / u32::MAX as f32 - 0.5) * grain;
            p = p.map(|v| v + g);
        }
        for i in 0..3 {
            px[i] = (p[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    let unit = w.max(h) / 1000.0;
    if a.blur > 0.0 {
        img = imageops::fast_blur(&img, n(a.blur) * 25.0 * unit);
    }
    if a.sharpen > 0.0 {
        let soft = imageops::fast_blur(&img, 1.4 * unit.max(0.6));
        let k = n(a.sharpen) * 1.5;
        for (p, s) in img.pixels_mut().zip(soft.pixels()) {
            for i in 0..3 {
                p[i] = (p[i] as f32 + (p[i] as f32 - s[i] as f32) * k).clamp(0.0, 255.0) as u8;
            }
        }
    }
    img
}

/// Hapus latar yang warnanya mirip tepi foto, merambat dari tepi sehingga warna sama di dalam objek tetap ada.
fn cutout(img: &mut RgbaImage, tol: f64) {
    let (w, h) = img.dimensions();
    let tol = (tol * 2.2) as i32;
    let near = |a: &Rgba<u8>, b: &Rgba<u8>, t: i32| (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).sum::<i32>() <= t;
    let mut gone = vec![false; (w * h) as usize];
    let mut stack: Vec<(u32, u32, Rgba<u8>)> = vec![];
    for (cx, cy) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        let base = *img.get_pixel(cx, cy);
        let edge = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
        stack.extend(edge.filter(|(x, y)| near(img.get_pixel(*x, *y), &base, tol)).map(|(x, y)| (x, y, base)));
    }
    while let Some((x, y, base)) = stack.pop() {
        let i = (y * w + x) as usize;
        if gone[i] || !near(img.get_pixel(x, y), &base, tol) {
            continue;
        }
        gone[i] = true;
        if x > 0 { stack.push((x - 1, y, base)) }
        if y > 0 { stack.push((x, y - 1, base)) }
        if x + 1 < w { stack.push((x + 1, y, base)) }
        if y + 1 < h { stack.push((x, y + 1, base)) }
    }
    // Tepi dihaluskan dari rata-rata topeng 3×3.
    for y in 0..h {
        for x in 0..w {
            let (mut keep, mut n) = (0u32, 0u32);
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    keep += u32::from(!gone[(yy * w + xx) as usize]);
                    n += 1;
                }
            }
            let p = img.get_pixel_mut(x, y);
            p[3] = if gone[(y * w + x) as usize] { 0 } else { (p[3] as u32 * keep / n) as u8 };
        }
    }
}

/// Isi area yang dikuas dari sekelilingnya, lapis demi lapis dari tepi ke dalam.
fn heal(img: &mut RgbaImage, dabs: &[[f64; 3]]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let fw = w as f64;
    let mut hole = vec![false; (w * h) as usize];
    for [x, y, r] in dabs {
        let (cx, cy, r) = (x * fw, y * fw, (r * fw).clamp(1.0, fw / 2.0));
        for yy in ((cy - r) as i32).max(0)..((cy + r) as i32 + 1).min(h) {
            for xx in ((cx - r) as i32).max(0)..((cx + r) as i32 + 1).min(w) {
                if (xx as f64 - cx).hypot(yy as f64 - cy) <= r {
                    hole[(yy * w + xx) as usize] = true;
                }
            }
        }
    }
    let mut left: Vec<i32> = (0..w * h).filter(|i| hole[*i as usize]).collect();
    let area = left.clone();
    if area.len() == hole.len() {
        return;
    }
    while !left.is_empty() {
        let mut done = vec![];
        left.retain(|i| {
            let (x, y) = (i % w, i / w);
            let (mut s, mut n) = ([0f32; 3], 0f32);
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let (a, b) = (x + dx, y + dy);
                    if (dx, dy) != (0, 0) && a >= 0 && b >= 0 && a < w && b < h && !hole[(b * w + a) as usize] {
                        let k = 1.0 / (dx * dx + dy * dy) as f32;
                        let p = img.get_pixel(a as u32, b as u32);
                        (0..3).for_each(|c| s[c] += p[c] as f32 * k);
                        n += k;
                    }
                }
            }
            if n > 0.0 {
                done.push((*i, s.map(|v| (v / n) as u8)));
            }
            n == 0.0
        });
        if done.is_empty() {
            break;
        }
        for (i, c) in done {
            let a = img.get_pixel((i % w) as u32, (i / w) as u32)[3];
            img.put_pixel((i % w) as u32, (i / w) as u32, Rgba([c[0], c[1], c[2], a]));
            hole[i as usize] = false;
        }
    }
}

/// Olah foto dan simpan hasilnya di cache. `max` membatasi sisi terpanjang.
pub fn process(settings: &Settings, src: &Path, a: &Adjust, max: u32) -> Result<(PathBuf, u32, u32)> {
    let m = std::fs::metadata(src).context("foto tidak ditemukan")?;
    let key = format!("foto1|{}|{:?}|{}|{max}|{}", src.display(), m.modified().ok(), m.len(), serde_json::to_string(a)?);
    let h: String = Sha256::digest(key.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    let dir = settings.work_dir.join("olah");
    std::fs::create_dir_all(&dir)?;
    let out = std::path::absolute(dir.join(format!("{h}.png")))?;
    if let Ok((w, h)) = image::image_dimensions(&out) {
        return Ok((out, w, h));
    }
    let mut img = load(src)?;
    let big = img.width().max(img.height());
    if big > max {
        let k = max as f64 / big as f64;
        img = imageops::resize(&img, (img.width() as f64 * k).max(1.0) as u32, (img.height() as f64 * k).max(1.0) as u32, imageops::FilterType::Triangle);
    }
    if a.person {
        crate::thumbnail::cutout(&crate::thumbnail::model(), &mut img)?;
    }
    let img = apply(img, a);
    let tmp = out.with_extension(format!("{}.png", uuid::Uuid::new_v4()));
    img.save(&tmp)?;
    std::fs::rename(tmp, &out)?;
    Ok((out, img.width(), img.height()))
}

fn flat(p: &Path) -> Result<image::RgbImage> {
    // JPEG tidak punya transparansi; area kosong menjadi putih.
    let i = load(p)?;
    Ok(image::RgbImage::from_fn(i.width(), i.height(), |x, y| {
        let q = i.get_pixel(x, y);
        let a = q[3] as u32;
        image::Rgb([0, 1, 2].map(|c| ((q[c] as u32 * a + 255 * (255 - a)) / 255) as u8))
    }))
}

fn jpeg(i: &image::RgbImage, q: u8) -> Result<Vec<u8>> {
    let mut v = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, q).encode_image(i)?;
    Ok(v)
}

fn pdf(pages: &[(Vec<u8>, u32, u32)]) -> Vec<u8> {
    let mut b = b"%PDF-1.4\n".to_vec();
    let mut at = vec![];
    let mut obj = |b: &mut Vec<u8>, head: String, stream: Option<&[u8]>| {
        at.push(b.len());
        b.extend(format!("{} 0 obj\n{head}\n", at.len()).bytes());
        if let Some(s) = stream {
            b.extend(b"stream\n");
            b.extend(s);
            b.extend(b"\nendstream\n");
        }
        b.extend(b"endobj\n");
    };
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 3 + i * 3)).collect();
    obj(&mut b, "<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    obj(&mut b, format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" ")), None);
    for (i, (j, w, h)) in pages.iter().enumerate() {
        let (pw, ph) = (*w as f64 * 0.75, *h as f64 * 0.75);
        obj(&mut b, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw} {ph}] /Contents {} 0 R /Resources << /XObject << /I {} 0 R >> >> >>", 4 + i * 3, 5 + i * 3), None);
        let c = format!("q {pw} 0 0 {ph} 0 0 cm /I Do Q");
        obj(&mut b, format!("<< /Length {} >>", c.len()), Some(c.as_bytes()));
        obj(&mut b, format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", j.len()), Some(j));
    }
    let x = b.len();
    b.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
    for o in &at {
        b.extend(format!("{o:010} 00000 n \n").bytes());
    }
    b.extend(format!("trailer << /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", at.len() + 1).bytes());
    b
}

/// Ekspor halaman yang sudah digambar QML. Mengembalikan berkas hasil.
pub async fn export(settings: &Settings, pages: &[PathBuf], title: &str, format: &str, delay: f64) -> Result<Vec<PathBuf>> {
    if pages.is_empty() {
        bail!("tidak ada halaman untuk diekspor");
    }
    let slug: String = title.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(50).collect();
    let dir = settings.output_dir.join("foto");
    std::fs::create_dir_all(&dir)?;
    let base = dir.join(format!("{}-{}", slug.trim_matches('-'), chrono::Local::now().format("%Y%m%d-%H%M%S")));
    let name = |suffix: &str| PathBuf::from(format!("{}{suffix}", base.display()));
    let one = pages.len() == 1;
    Ok(match format {
        "png" | "jpg" | "webp" => {
            let mut out = vec![];
            for (i, p) in pages.iter().enumerate() {
                let f = name(&if one { format!(".{format}") } else { format!("-{}.{format}", i + 1) });
                match format {
                    "png" => load(p)?.save(&f)?,
                    "jpg" => std::fs::write(&f, jpeg(&flat(p)?, 92)?)?,
                    _ => load(p)?.save_with_format(&f, image::ImageFormat::WebP)?,
                }
                out.push(f);
            }
            out
        }
        "pdf" => {
            let list = pages.iter().map(|p| flat(p).and_then(|i| Ok((jpeg(&i, 92)?, i.width(), i.height())))).collect::<Result<Vec<_>>>()?;
            let f = name(".pdf");
            std::fs::write(&f, pdf(&list))?;
            vec![f]
        }
        "gif" => {
            use image::codecs::gif::{GifEncoder, Repeat};
            let f = name(".gif");
            let mut e = GifEncoder::new_with_speed(std::io::BufWriter::new(std::fs::File::create(&f)?), 10);
            e.set_repeat(Repeat::Infinite)?;
            let mut size = None;
            for p in pages {
                let i = load(p)?;
                let k = (720.0 / i.width().max(i.height()) as f64).min(1.0);
                let s = *size.get_or_insert(((i.width() as f64 * k) as u32, (i.height() as f64 * k) as u32));
                let i = imageops::resize(&i, s.0.max(1), s.1.max(1), imageops::FilterType::Triangle);
                e.encode_frame(image::Frame::from_parts(i, 0, 0, image::Delay::from_saturating_duration(Duration::from_secs_f64(delay.clamp(0.05, 10.0)))))?;
            }
            vec![f]
        }
        "mp4" => {
            let f = name(".mp4");
            let mut c = proc::cmd(&settings.ffmpeg_path);
            c.args(["-v", "error", "-y"]);
            let d = delay.clamp(0.5, 10.0);
            let (w, h) = image::image_dimensions(&pages[0])?;
            let (w, h) = (w / 2 * 2, h / 2 * 2);
            let mut fc = String::new();
            for (i, p) in pages.iter().enumerate() {
                c.args(["-loop", "1", "-framerate", "30", "-t", &d.to_string(), "-i"]).arg(p);
                fc += &format!("[{i}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:white,setsar=1,format=yuv420p[v{i}];");
            }
            fc += &(0..pages.len()).map(|i| format!("[v{i}]")).collect::<String>();
            fc += &format!("concat=n={}:v=1:a=0[v]", pages.len());
            c.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-filter_complex", &fc, "-map", "[v]", "-map", &format!("{}:a", pages.len()), "-shortest"])
                .args(["-c:v", "libx264", "-crf", "18", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart"])
                .arg(&f);
            proc::run(c, Duration::from_secs(900), "video slide").await?;
            vec![f]
        }
        _ => bail!("format tidak dikenal"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> RgbaImage {
        // Kotak merah di latar putih, dengan titik putih di dalamnya.
        RgbaImage::from_fn(60, 40, |x, y| {
            let inside = (15..45).contains(&x) && (10..30).contains(&y);
            let hole = (28..32).contains(&x) && (18..22).contains(&y);
            if inside && !hole { Rgba([200, 30, 30, 255]) } else { Rgba([250, 250, 250, 255]) }
        })
    }

    #[test]
    fn cutout_keeps_inner_color() {
        let i = apply(scene(), &Adjust { cutout: 20.0, ..Default::default() });
        assert_eq!((i.get_pixel(2, 2)[3], i.get_pixel(20, 20)[3], i.get_pixel(30, 20)[3]), (0, 255, 255));
    }

    #[test]
    fn crop_rotate_neutral_and_heal() {
        assert_eq!(apply(scene(), &Adjust::default()), scene());
        let i = apply(scene(), &Adjust { crop: [0.5, 0.0, 0.0, 0.0], rotate: 90, ..Default::default() });
        assert_eq!(i.dimensions(), (40, 30));
        let i = apply(scene(), &Adjust { erase: vec![[0.5, 20.0 / 60.0, 0.08]], ..Default::default() });
        assert!(i.get_pixel(30, 20)[1] < 60, "{:?}", i.get_pixel(30, 20));
        let m = apply(scene(), &Adjust { look: "mono".into(), ..Default::default() });
        let p = m.get_pixel(20, 20);
        assert!(p[0].abs_diff(p[1]) <= 2 && p[1].abs_diff(p[2]) <= 2);
    }

    #[tokio::test]
    async fn exports_formats() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings { output_dir: d.path().into(), work_dir: d.path().join("w"), ..Default::default() };
        let p = d.path().join("a.png");
        scene().save(&p).unwrap();
        for f in ["png", "jpg", "webp", "pdf", "gif"] {
            let o = export(&s, &[p.clone(), p.clone()], "Uji coba", f, 0.5).await.unwrap();
            assert_eq!(o.len(), if ["pdf", "gif"].contains(&f) { 1 } else { 2 });
            assert!(std::fs::metadata(&o[0]).unwrap().len() > 100);
        }
        let (o, w, _) = process(&s, &p, &Adjust { brightness: 10.0, ..Default::default() }, 30).unwrap();
        assert!(o.exists() && w == 30);
    }
}
