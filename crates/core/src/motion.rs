//! Keyframe (posisi, ukuran, putaran, kepekatan) dan topeng untuk klip video serta lapisan.

use crate::config::Settings;
use crate::editor::{FPS, VideoItem};
use crate::{fx, proc, render};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// Keadaan item pada satu saat. `x`,`y` titik tengah 0–1 dari kanvas; `s` skala (video) atau lebar (lapisan).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub s: f64,
    pub r: f64,
    pub o: f64,
}

impl Default for Pose {
    fn default() -> Self {
        Pose { x: 0.5, y: 0.5, s: 1.0, r: 0.0, o: 100.0 }
    }
}

impl Pose {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn checked(self) -> Self {
        let f = |v: f64, d: f64, a: f64, b: f64| if v.is_finite() { v.clamp(a, b) } else { d };
        Pose { x: f(self.x, 0.5, -1.0, 2.0), y: f(self.y, 0.5, -1.0, 2.0), s: f(self.s, 1.0, 0.02, 4.0), r: f(self.r, 0.0, -1080.0, 1080.0), o: f(self.o, 100.0, 0.0, 100.0) }
    }
}

/// Satu titik keyframe; `t` detik dari awal item. Boleh di luar item setelah dipotong, supaya geraknya tetap sama.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub t: f64,
    #[serde(flatten)]
    pub pose: Pose,
    /// Cara bergerak ke titik berikutnya: "" rata, `halus`, `diam`, atau kurva `b:x1,y1,x2,y2`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ease: String,
    /// Lengkungan jalur ke titik berikutnya: simpangan titik tengahnya dari garis lurus, 0–1 dari kanvas.
    #[serde(default, skip_serializing_if = "straight")]
    pub bend: [f64; 2],
}

fn straight(b: &[f64; 2]) -> bool {
    *b == [0.0; 2]
}

/// Titik kendali kurva bezier dari `b:x1,y1,x2,y2`.
pub fn bezier(ease: &str) -> Option<[f64; 4]> {
    let v: Vec<f64> = ease.strip_prefix("b:")?.split(',').map(|x| x.trim().parse().ok().filter(|x: &f64| x.is_finite())).collect::<Option<_>>()?;
    let b: [f64; 4] = v.try_into().ok()?;
    ((0.0..=1.0).contains(&b[0]) && (0.0..=1.0).contains(&b[2]) && (-2.0..=3.0).contains(&b[1]) && (-2.0..=3.0).contains(&b[3])).then_some(b)
}

/// Kemajuan gerak 0–1 (boleh melewati) pada bagian waktu `p`.
pub fn progress(ease: &str, p: f64) -> f64 {
    match ease {
        "diam" => 0.0,
        "halus" => p * p * (3.0 - 2.0 * p),
        _ => {
            let Some([x1, y1, x2, y2]) = bezier(ease) else { return p };
            let f = |a: f64, b: f64, u: f64| 3.0 * (1.0 - u) * (1.0 - u) * u * a + 3.0 * (1.0 - u) * u * u * b + u * u * u;
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..30 {
                let m = (lo + hi) / 2.0;
                if f(x1, x2, m) < p { lo = m } else { hi = m }
            }
            f(y1, y2, (lo + hi) / 2.0)
        }
    }
}

pub const EASES: [&str; 3] = ["", "halus", "diam"];
const NEAR: f64 = 0.5 / FPS;

pub fn at(keys: &[Key], t: f64) -> Option<Pose> {
    let (first, last) = (keys.first()?, keys.last()?);
    if t <= first.t {
        return Some(first.pose);
    }
    if t >= last.t {
        return Some(last.pose);
    }
    let i = keys.windows(2).position(|w| t < w[1].t)?;
    let (a, b) = (&keys[i], &keys[i + 1]);
    let p = (t - a.t) / (b.t - a.t).max(1e-6);
    let p = progress(&a.ease, p);
    let q = 4.0 * p * (1.0 - p);
    let m = |f: fn(&Pose) -> f64| f(&a.pose) + (f(&b.pose) - f(&a.pose)) * p;
    Some(Pose { x: m(|p| p.x) + q * a.bend[0], y: m(|p| p.y) + q * a.bend[1], s: m(|p| p.s), r: m(|p| p.r), o: m(|p| p.o) })
}

/// Pasang atau perbarui titik di waktu `t`.
pub fn put(keys: &mut Vec<Key>, t: f64, pose: Pose) {
    let pose = pose.checked();
    if let Some(k) = keys.iter_mut().find(|k| (k.t - t).abs() < NEAR) {
        k.pose = pose;
        return;
    }
    let i = keys.partition_point(|k| k.t < t);
    // Titik baru meneruskan cara bergerak ruas yang dipotongnya.
    let ease = i.checked_sub(1).map(|j| keys[j].ease.clone()).unwrap_or_default();
    keys.insert(i, Key { t, pose, ease, bend: [0.0; 2] });
}

pub fn remove(keys: &mut Vec<Key>, t: f64) -> Result<()> {
    let n = keys.len();
    keys.retain(|k| (k.t - t).abs() >= NEAR);
    if n == keys.len() {
        bail!("tidak ada keyframe di sini");
    }
    Ok(())
}

pub fn set_ease(keys: &mut [Key], t: f64, ease: &str) -> Result<()> {
    if !EASES.contains(&ease) && bezier(ease).is_none() {
        bail!("gaya gerak tidak dikenal");
    }
    match keys.iter_mut().rfind(|k| k.t <= t + NEAR) {
        Some(k) => k.ease = ease.into(),
        None => bail!("belum ada keyframe sebelum waktu ini"),
    }
    Ok(())
}

/// Pindahkan titik ke waktu lain; berhenti sebelum melewati tetangganya.
pub fn slide(keys: &mut [Key], t: f64, to: f64) -> Result<()> {
    let i = keys.iter().position(|k| (k.t - t).abs() < NEAR).ok_or_else(|| anyhow::anyhow!("tidak ada keyframe di sini"))?;
    let gap = 1.0 / FPS;
    let lo = i.checked_sub(1).map_or(f64::NEG_INFINITY, |j| keys[j].t + gap);
    let hi = keys.get(i + 1).map_or(f64::INFINITY, |k| k.t - gap);
    keys[i].t = to.clamp(lo, hi.max(lo));
    Ok(())
}

pub fn set_bend(keys: &mut [Key], t: f64, bend: [f64; 2]) -> Result<()> {
    if bend.iter().any(|b| !b.is_finite()) {
        bail!("lengkungan tidak valid");
    }
    match keys.iter_mut().rfind(|k| k.t <= t + NEAR) {
        Some(k) => k.bend = bend.map(|b| b.clamp(-1.5, 1.5)),
        None => bail!("belum ada keyframe sebelum waktu ini"),
    }
    Ok(())
}

pub fn shift(keys: &mut [Key], d: f64) {
    keys.iter_mut().for_each(|k| k.t += d);
}

/// Besaran pose menurut urutannya: x, y, skala, putaran, kepekatan.
fn part(p: &Pose, i: usize) -> f64 {
    [p.x, p.y, p.s, p.r, p.o][i]
}

/// Rumus FFmpeg untuk satu besaran; `t` nama variabel waktu sejak awal item.
pub fn expr(keys: &[Key], t: &str, i: usize) -> String {
    let Some(last) = keys.last() else { return "0".into() };
    let mut out = format!("{:.5}", part(&last.pose, i));
    for w in keys.windows(2).rev() {
        let (a, b) = (part(&w[0].pose, i), part(&w[1].pose, i));
        let bend = if i < 2 { w[0].bend[i] } else { 0.0 };
        let seg = if w[0].ease == "diam" || ((a - b).abs() < 1e-6 && bend == 0.0) {
            format!("{a:.5}")
        } else {
            let p = format!("clip(({t}-({:.4}))/{:.4},0,1)", w[0].t, (w[1].t - w[0].t).max(1e-4));
            let p = if w[0].ease == "halus" {
                format!("({p}*{p}*(3-2*{p}))")
            } else if bezier(&w[0].ease).is_some() {
                // Kurva didekati ruas lurus; selisihnya di bawah satu piksel.
                const N: usize = 20;
                let at = |k: usize| progress(&w[0].ease, k as f64 / N as f64);
                let l = (w[1].t - w[0].t).max(1e-4) / N as f64;
                let s: Vec<String> = (0..N).map(|k| format!("{:.5}*clip(({t}-({:.4}))/{l:.5},0,1)", at(k + 1) - at(k), w[0].t + l * k as f64)).collect();
                format!("({})", s.join("+"))
            } else {
                p
            };
            let mut e = format!("({a:.5}+({:.5})*{p}", b - a);
            if bend != 0.0 {
                e += &format!("+({:.5})*{p}*(1-{p})", 4.0 * bend);
            }
            e + ")"
        };
        out = format!("if(lt({t},{:.4}),{seg},{out})", w[1].t);
    }
    out
}

// ---------------- animasi masuk, keluar, dan kombinasi ----------------

/// Simpangan x, y (bagian kanvas), skala (bagian ukuran), putaran (derajat), kepekatan (bagian) di awal animasi.
/// `true` = melewati sasaran sedikit lalu kembali.
pub const EDGE_ANIMS: &[(&str, &str, [f64; 5], bool)] = &[
    ("fade", "Fade", [0.0, 0.0, 0.0, 0.0, -1.0], false), ("naik", "Slide up", [0.0, 0.3, 0.0, 0.0, -1.0], false), ("turun", "Slide down", [0.0, -0.3, 0.0, 0.0, -1.0], false),
    ("kiri", "Dari kiri", [-1.2, 0.0, 0.0, 0.0, 0.0], false), ("kanan", "Dari kanan", [1.2, 0.0, 0.0, 0.0, 0.0], false), ("zoomin", "Zoom in", [0.0, 0.0, -0.6, 0.0, -1.0], false),
    ("zoomout", "Zoom out", [0.0, 0.0, 0.7, 0.0, -1.0], false), ("pop", "Pop", [0.0, 0.0, -1.0, 0.0, 0.0], true), ("putar", "Spin", [0.0, 0.0, -0.8, -220.0, -1.0], false),
    ("jatuh", "Drop", [0.0, -1.1, 0.0, 0.0, 0.0], true), ("ayun", "Swing", [0.0, 0.0, 0.0, -35.0, -1.0], true),
];

/// Ayunan selama klip tampil dan lama satu putarannya; `true` = berputar terus, bukan bolak-balik.
pub const LOOP_ANIMS: &[(&str, &str, [f64; 5], f64, bool)] = &[
    ("denyut", "Pulse", [0.0, 0.0, 0.07, 0.0, 0.0], 0.8, false), ("ayun", "Swing", [0.0, 0.0, 0.0, 7.0, 0.0], 1.6, false), ("melayang", "Float", [0.0, 0.02, 0.0, 0.0, 0.0], 2.4, false),
    ("goyang", "Wiggle", [0.012, 0.0, 0.0, 2.0, 0.0], 0.25, false), ("kedip", "Blink", [0.0, 0.0, 0.0, 0.0, -0.7], 0.6, false), ("putar", "Rotate", [0.0, 0.0, 0.0, 360.0, 0.0], 4.0, true),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Anims {
    pub enter: String,
    pub exit: String,
    pub looped: String,
    pub enter_dur: f64,
    pub exit_dur: f64,
}

impl Default for Anims {
    fn default() -> Self {
        Anims { enter: String::new(), exit: String::new(), looped: String::new(), enter_dur: 0.5, exit_dur: 0.5 }
    }
}

impl Anims {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn active(&self) -> bool {
        !(self.enter.is_empty() && self.exit.is_empty() && self.looped.is_empty())
    }

    pub fn checked(mut self) -> Result<Self> {
        for x in [&self.enter, &self.exit] {
            if !x.is_empty() && !EDGE_ANIMS.iter().any(|a| a.0 == x) {
                bail!("animasi '{x}' tidak dikenal");
            }
        }
        if !self.looped.is_empty() && !LOOP_ANIMS.iter().any(|a| a.0 == self.looped) {
            bail!("animasi '{}' tidak dikenal", self.looped);
        }
        self.enter_dur = self.enter_dur.clamp(0.1, 5.0);
        self.exit_dur = self.exit_dur.clamp(0.1, 5.0);
        Ok(self)
    }

    /// Simpangan terbesar satu besaran, untuk menyiapkan ruang gambar.
    pub fn reach(&self, i: usize) -> f64 {
        let e = |id: &str| EDGE_ANIMS.iter().find(|a| a.0 == id).map_or(0.0, |a| if a.3 { a.2[i].max(a.2[i] * -0.1) } else { a.2[i] }.max(0.0));
        let l = LOOP_ANIMS.iter().find(|a| a.0 == self.looped).map_or(0.0, |a| a.2[i].abs());
        e(&self.enter).max(e(&self.exit)) + l
    }

    pub fn touches(&self, i: usize) -> bool {
        EDGE_ANIMS.iter().any(|a| (a.0 == self.enter || a.0 == self.exit) && a.2[i] != 0.0) || LOOP_ANIMS.iter().any(|a| a.0 == self.looped && a.2[i] != 0.0)
    }

    /// Jumlah simpangan sebagai rumus FFmpeg. Hitungan yang sama ada di `Editor.qml` (`simpangan`).
    fn terms(&self, t: &str, dur: f64, i: usize) -> String {
        let mut out = String::from("0");
        let (din, dout) = (self.enter_dur.min(dur), self.exit_dur.min(dur));
        for (id, q) in [(&self.enter, format!("(1-clip({t}/{din:.4},0,1))")), (&self.exit, format!("(1-clip(({dur:.4}-{t})/{dout:.4},0,1))"))] {
            if let Some(a) = EDGE_ANIMS.iter().find(|a| a.0 == id).filter(|a| a.2[i] != 0.0) {
                let k = if a.3 { format!("{q}*{q}*(2.7*{q}-1.7)") } else { format!("{q}*{q}*{q}") };
                out += &format!("+({:.4})*{k}", a.2[i]);
            }
        }
        if let Some(a) = LOOP_ANIMS.iter().find(|a| a.0 == self.looped).filter(|a| a.2[i] != 0.0) {
            out += &if a.4 { format!("+({:.4})*{t}/{:.4}", a.2[i], a.3) } else { format!("+({:.4})*sin(2*PI*{t}/{:.4})", a.2[i], a.3) };
        }
        out
    }

    /// Rumus besaran `i` dari keyframe ditambah animasinya.
    pub fn expr(&self, keys: &[Key], t: &str, dur: f64, i: usize) -> String {
        let base = expr(keys, t, i);
        if !self.touches(i) {
            return base;
        }
        let d = self.terms(t, dur, i);
        match i {
            2 => format!("({base})*max(0,1+({d}))"),
            4 => format!("clip(({base})*(1+({d})),0,100)"),
            _ => format!("({base})+({d})"),
        }
    }
}

/// Topeng: hanya bagian di dalam bentuk yang terlihat. Ukuran 0–1 dari item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cut {
    /// kotak, bulat, belah, pita, hati, bintang
    pub shape: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
    /// Kelembutan tepi dan kebulatan sudut, 0–100.
    pub feather: f64,
    pub round: f64,
    pub invert: bool,
}

pub const SHAPES: [(&str, &str); 6] = [("kotak", "Kotak"), ("bulat", "Bulat"), ("belah", "Belah"), ("pita", "Pita"), ("hati", "Hati"), ("bintang", "Bintang")];

impl Default for Cut {
    fn default() -> Self {
        Cut { shape: "bulat".into(), x: 0.5, y: 0.5, w: 0.7, h: 0.7, r: 0.0, feather: 0.0, round: 0.0, invert: false }
    }
}

impl Cut {
    pub fn checked(mut self) -> Result<Self> {
        if !SHAPES.iter().any(|s| s.0 == self.shape) {
            bail!("bentuk mask tidak dikenal");
        }
        if [self.x, self.y, self.w, self.h, self.r, self.feather, self.round].iter().any(|v| !v.is_finite()) {
            bail!("nilai mask tidak valid");
        }
        (self.x, self.y) = (self.x.clamp(-0.5, 1.5), self.y.clamp(-0.5, 1.5));
        (self.w, self.h) = (self.w.clamp(0.02, 3.0), self.h.clamp(0.02, 3.0));
        (self.r, self.feather, self.round) = (self.r.clamp(-360.0, 360.0), self.feather.clamp(0.0, 100.0), self.round.clamp(0.0, 100.0));
        Ok(self)
    }

    /// Kepekatan 0–1 di piksel (`px`,`py`) pada gambar `w`×`h`.
    pub(crate) fn value(&self, px: f64, py: f64, w: f64, h: f64) -> f64 {
        let (dx, dy) = (px - self.x * w, py - self.y * h);
        let (s, c) = self.r.to_radians().sin_cos();
        let (x, y) = (dx * c + dy * s, dy * c - dx * s);
        let (a, b) = (self.w * w / 2.0, self.h * h / 2.0);
        let m = a.min(b);
        // Jarak kira-kira ke tepi dalam piksel; negatif di dalam.
        let d = match self.shape.as_str() {
            "belah" => y,
            "pita" => y.abs() - b,
            "bulat" => ((x / a).hypot(y / b) - 1.0) * m,
            "hati" => {
                let f = |x: f64, y: f64| {
                    let (u, v) = (x / a * 1.16, 0.12 - y / b * 1.12);
                    (u * u + v * v - 1.0).powi(3) - u * u * v * v * v
                };
                let v = f(x, y);
                let g = (f(x + 0.5, y) - f(x - 0.5, y)).hypot(f(x, y + 0.5) - f(x, y - 0.5));
                (v / g.max(1e-9)).clamp(-m, m)
            }
            "bintang" => {
                let (u, v) = (x / a, y / b);
                let k = std::f64::consts::PI / 5.0;
                let t = (u.atan2(-v).rem_euclid(2.0 * k) - k).abs();
                // Garis lurus dari ujung (jari-jari 1) ke lekuk (jari-jari 0,42).
                let (qx, qy) = (u.hypot(v) * (k - t).cos(), u.hypot(v) * (k - t).sin());
                let (ix, iy) = (0.42 * k.cos(), 0.42 * k.sin());
                let (ex, ey) = (ix - 1.0, iy);
                (ey * (qx - 1.0) - ex * qy) / ex.hypot(ey) * m
            }
            _ => {
                let r = m * self.round / 100.0;
                let (qx, qy) = (x.abs() - a + r, y.abs() - b + r);
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
            }
        };
        let soft = (self.feather / 100.0 * w.min(h) * 0.5).max(1.0);
        let v = (0.5 - d / soft).clamp(0.0, 1.0);
        if self.invert { 1.0 - v } else { v }
    }
}

/// Gambar topeng seukuran item. `alpha` untuk pratinjau, abu-abu untuk FFmpeg.
pub fn mask_file(settings: &Settings, cut: Option<&Cut>, base: &str, w: u32, h: u32, alpha: bool) -> Result<PathBuf> {
    let out = fx::cache(settings, &(cut, base, w, h, alpha, "topeng2"), "", "png")?;
    if out.exists() {
        return Ok(out);
    }
    let under = if base.is_empty() { None } else { Some(image::open(fx::mask_png(settings, base, w, h)?)?.to_luma8()) };
    let v = |x: u32, y: u32| {
        let c = cut.map(|c| c.value(x as f64 + 0.5, y as f64 + 0.5, w as f64, h as f64)).unwrap_or(1.0);
        let u = under.as_ref().map(|i| i.get_pixel(x, y).0[0] as f64).unwrap_or(255.0);
        (c * u).round() as u8
    };
    if alpha {
        image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([255, 255, 255, v(x, y)])).save(&out)?;
    } else {
        image::GrayImage::from_fn(w, h, |x, y| image::Luma([v(x, y)])).save(&out)?;
    }
    Ok(out)
}

/// Kalikan kepekatan `[from]` dengan rumus `o` (0–100) yang berubah terhadap waktu; hasil `[to]`.
pub fn opacity_chain(from: &str, to: &str, o: &str, dur: f64, w: u32, h: u32) -> String {
    format!("[{from}]split[{to}a][{to}b];[{to}b]alphaextract[{to}c];color=white:s=2x2:r={FPS}:d={dur:.4},format=gray,geq=lum='2.55*({o})',scale={w}:{h}:flags=neighbor[{to}d];\
[{to}c][{to}d]blend=all_mode=multiply:shortest=1[{to}e];[{to}a][{to}e]alphamerge[{to}];")
}

pub fn moves(v: &VideoItem) -> bool {
    !v.src.is_empty() && (!v.pose.is_default() || !v.keys.is_empty() || v.cut.is_some() || v.anims.active())
}

/// Olah klip bergerak atau bertopeng menjadi video seukuran kanvas.
pub async fn bake(settings: &Settings, v: &VideoItem, size: (u32, u32)) -> Result<PathBuf> {
    let out = fx::cache(settings, &(v.inp, v.dur, v.look, v.zoom, v.cam, &v.pose, &v.keys, &v.cut, &v.anims, v.has_audio, size, "gerak2"), &v.src, "mp4")?;
    if out.exists() {
        return Ok(out);
    }
    let (w, h) = size;
    let keys = if v.keys.is_empty() { vec![Key { t: 0.0, pose: v.pose, ease: String::new(), bend: [0.0; 2] }] } else { v.keys.clone() };
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-ss", &format!("{:.4}", v.inp), "-t", &format!("{:.4}", v.dur), "-i"]).arg(std::path::absolute(&v.src)?);
    let mut fc = render::compose_chain(settings, v, 0, v.dur, size, "k0").await?;
    let mut cur = "k1";
    if let Some(cut) = &v.cut {
        c.args(["-loop", "1", "-framerate", "30", "-t", &format!("{:.4}", v.dur), "-i"]).arg(mask_file(settings, Some(cut), "", w, h, false)?);
        fc += "[k0]format=rgba[ka];[1:v]format=gray[kb];[ka][kb]alphamerge=shortest=1[k1];";
    } else {
        fc += "[k0]format=rgba[k1];";
    }
    let e = |t: &str, i: usize| v.anims.expr(&keys, t, v.dur, i);
    if keys.iter().any(|k| k.pose.o < 100.0) || v.anims.touches(4) {
        fc += &opacity_chain(cur, "k2", &e("T", 4), v.dur, w, h);
        cur = "k2";
    }
    let s = e("t", 2);
    fc += &format!("[{cur}]scale=w='max(2,2*trunc({w}*({s})/2))':h='max(2,2*trunc({h}*({s})/2))':eval=frame");
    if keys.iter().any(|k| k.pose.r != 0.0) || v.anims.touches(3) {
        // Ukuran keluaran `rotate` tetap, jadi disiapkan untuk skala terbesar.
        let m = keys.iter().map(|k| k.pose.s).fold(0.0, f64::max) * (1.0 + v.anims.reach(2));
        let side = 2 * (((w as f64).hypot(h as f64) * m / 2.0).ceil() as u32 + 1);
        fc += &format!(",pad={side}:{side}:(ow-iw)/2:(oh-ih)/2:color=black@0:eval=frame,rotate=a='({})*PI/180':c=black@0", e("t", 3));
    }
    fc += &format!("[k3];color=black:s={w}x{h}:r={FPS}:d={:.4}[k4];[k4][k3]overlay=x='({})*W-w/2':y='({})*H-h/2':eval=frame:shortest=1,setsar=1,format=yuv420p[v]",
        v.dur, e("t", 0), e("t", 1));
    let tmp = out.with_extension("sementara.mp4");
    // Kurva banyak titik bisa melewati batas panjang perintah Windows.
    let script = out.with_extension("filter.txt");
    std::fs::write(&script, &fc)?;
    let flag = proc::filter_file(&settings.ffmpeg_path).await;
    c.arg(flag).arg(&script).args(["-map", "[v]"]);
    if v.has_audio {
        c.args(["-map", "0:a:0", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"]);
    }
    c.args(["-t", &format!("{:.4}", v.dur), "-c:v", "libx264", "-preset", "veryfast", "-crf", "16"]).arg(&tmp);
    let r = proc::run(c, Duration::from_secs(1200), "FFmpeg keyframe").await;
    let _ = std::fs::remove_file(&script);
    r?;
    std::fs::rename(&tmp, &out)?;
    Ok(out)
}

/// Berkas topeng untuk pratinjau.
pub fn preview_mask(settings: &Settings, cut: Option<&Cut>, base: &str, aspect: f64) -> Result<PathBuf> {
    let (w, h) = if aspect >= 1.0 { (640.0, 640.0 / aspect) } else { (640.0 * aspect, 640.0) };
    mask_file(settings, cut, base, (w.round() as u32).max(2), (h.round() as u32).max(2), true)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn k(t: f64, x: f64, ease: &str) -> Key {
        Key { t, pose: Pose { x, ..Default::default() }, ease: ease.into(), bend: [0.0; 2] }
    }

    #[test]
    fn interpolates_and_edits_keys() {
        let mut l = vec![k(0.0, 0.0, ""), k(2.0, 1.0, "diam"), k(3.0, 0.0, "")];
        assert_eq!(at(&l, 1.0).unwrap().x, 0.5);
        assert_eq!(at(&l, 2.9).unwrap().x, 1.0);
        assert_eq!((at(&l, -1.0).unwrap().x, at(&l, 9.0).unwrap().x), (0.0, 0.0));
        put(&mut l, 1.0, Pose { x: 0.9, ..Default::default() });
        put(&mut l, 1.01, Pose { x: 0.8, ..Default::default() });
        assert_eq!((l.len(), l[1].pose.x), (4, 0.8));
        remove(&mut l, 1.0).unwrap();
        assert!(remove(&mut l, 1.0).is_err() && set_ease(&mut l, 0.5, "x").is_err());
        set_ease(&mut l, 0.5, "halus").unwrap();
        assert_eq!(l[0].ease, "halus");
        assert!(at(&[], 0.0).is_none());
    }

    #[test]
    fn curves_bends_and_moves() {
        let mut l = vec![k(0.0, 0.0, "b:0.42,0,0.58,1"), k(2.0, 1.0, "")];
        assert!((at(&l, 1.0).unwrap().x - 0.5).abs() < 1e-6);
        assert!(at(&l, 0.4).unwrap().x < 0.15 && at(&l, 1.6).unwrap().x > 0.85);
        set_ease(&mut l, 0.0, "b:0.34,1.56,0.64,1").unwrap();
        assert!(at(&l, 1.4).unwrap().x > 1.0);
        assert!(set_ease(&mut l, 0.0, "b:2,0,0,1").is_err() && set_ease(&mut l, 0.0, "b:1,2").is_err());
        set_ease(&mut l, 0.0, "").unwrap();
        set_bend(&mut l, 0.0, [0.0, 0.2]).unwrap();
        assert!((at(&l, 1.0).unwrap().y - 0.7).abs() < 1e-9 && at(&l, 0.0).unwrap().y == 0.5);
        slide(&mut l, 0.0, 5.0).unwrap();
        assert!(l[0].t < l[1].t);
        assert!(slide(&mut l, 9.0, 1.0).is_err());
        assert!(Anims { enter: "x".into(), ..Default::default() }.checked().is_err());
    }

    #[test]
    fn masks_cover_expected_area() {
        let v = |s: &str, x: f64, y: f64, invert: bool| Cut { shape: s.into(), w: 0.8, h: 0.8, invert, ..Default::default() }.checked().unwrap().value(x, y, 200.0, 200.0);
        for s in SHAPES.iter().filter(|s| s.0 != "belah") {
            assert!(v(s.0, 100.0, 100.0, false) > 0.9, "{}", s.0);
            assert!(v(s.0, 100.0, 100.0, true) < 0.1, "{}", s.0);
            assert!(v(s.0, 2.0, 198.0, false) < 0.1, "{}", s.0);
        }
        assert!(v("belah", 100.0, 20.0, false) > 0.9 && v("belah", 100.0, 180.0, false) < 0.1);
        assert!(Cut { shape: "segi".into(), ..Default::default() }.checked().is_err());
    }
}
