//! Pendeteksi wajah lokal (YuNet, MIT) supaya letak facecam ketemu tanpa memakai kuota AI.

use crate::facecam::Cam;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, OnceLock};
use tract_onnx::prelude::*;

const SIDE: usize = 640;
/// Ukuran cuplikan yang dibaca: lebar × tinggi, RGB.
pub const FRAME: (usize, usize) = (1280, 720);
const SURE: f32 = 0.6;

type Net = Arc<TypedRunnableModel>;

fn net() -> Result<&'static Net> {
    static NET: OnceLock<std::result::Result<Net, String>> = OnceLock::new();
    NET.get_or_init(|| {
        let load = || -> TractResult<Net> {
            tract_onnx::onnx()
                .model_for_read(&mut &include_bytes!("../assets/wajah/yunet.onnx")[..])?
                .with_input_fact(0, f32::fact([1, 3, SIDE, SIDE]).into())?
                .into_optimized()?
                .into_runnable()
        };
        load().map_err(|e| format!("{e:#}"))
    })
    .as_ref()
    .map_err(|e| anyhow::anyhow!("pendeteksi wajah: {e}"))
}

/// Satu wajah: kotak 0–1 dari gambar dan nilai yakinnya.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub at: Cam,
    pub score: f32,
}

fn overlap(a: Cam, b: Cam) -> f64 {
    let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    if w <= 0.0 || h <= 0.0 { return 0.0 }
    w * h / (a[2] * a[3] + b[2] * b[3] - w * h)
}

/// Wajah di satu petak `size`×`size` piksel mulai (`x0`,`y0`); di luar gambar dianggap hitam.
fn look(net: &Net, rgb: &[u8], x0: usize, size: usize) -> Result<Vec<Face>> {
    let (iw, ih) = FRAME;
    let step = size as f64 / SIDE as f64;
    let mut input = tract_ndarray::Array4::<f32>::zeros((1, 3, SIDE, SIDE));
    let n = step.round().max(1.0) as usize;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (sx, sy) = (x0 + (x as f64 * step) as usize, (y as f64 * step) as usize);
            if sx + n > iw || sy + n > ih { continue }
            for c in 0..3 {
                // Rata-rata petak, urutan BGR.
                let sum: u32 = (0..n).flat_map(|j| (0..n).map(move |i| (i, j))).map(|(i, j)| rgb[((sy + j) * iw + sx + i) * 3 + 2 - c] as u32).sum();
                input[[0, c, y, x]] = sum as f32 / (n * n) as f32;
            }
        }
    }
    let out = net.run(tvec!(Tensor::from(input).into()))?;
    ensure!(out.len() >= 9, "keluaran model wajah tidak dikenal");
    let mut l = vec![];
    for (k, stride) in [8usize, 16, 32].into_iter().enumerate() {
        let (cls, obj, bbox) = (out[k].to_plain_array_view::<f32>()?, out[k + 3].to_plain_array_view::<f32>()?, out[k + 6].to_plain_array_view::<f32>()?);
        let side = SIDE / stride;
        for i in 0..side * side {
            let score = (cls[[0, i, 0]].clamp(0.0, 1.0) * obj[[0, i, 0]].clamp(0.0, 1.0)).sqrt();
            if score < SURE { continue }
            let b = |j: usize| bbox[[0, i, j]] as f64;
            let s = stride as f64;
            let (w, h) = (b(2).exp() * s * step, b(3).exp() * s * step);
            let (x, y) = (((i % side) as f64 + b(0)) * s * step + x0 as f64 - w / 2.0, ((i / side) as f64 + b(1)) * s * step - h / 2.0);
            l.push(Face { at: [x / iw as f64, y / ih as f64, w / iw as f64, h / ih as f64], score });
        }
    }
    Ok(l)
}

/// Semua wajah di satu cuplikan RGB berukuran `FRAME`.
pub fn faces(rgb: &[u8]) -> Result<Vec<Face>> {
    ensure!(rgb.len() == FRAME.0 * FRAME.1 * 3, "ukuran cuplikan tidak sesuai");
    let net = net().context("memuat model")?;
    // Sekali seluruh gambar, lalu separuh kiri dan kanan dengan ukuran asli untuk facecam yang kecil.
    let mut l = look(net, rgb, 0, SIDE * 2)?;
    l.extend(look(net, rgb, 0, SIDE)?);
    l.extend(look(net, rgb, FRAME.0 - SIDE, SIDE)?);
    l.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut keep: Vec<Face> = vec![];
    for f in l {
        if keep.iter().all(|k| overlap(k.at, f.at) < 0.3) {
            keep.push(f);
        }
    }
    Ok(keep)
}

/// Wajah yang menetap di tempat yang sama pada banyak cuplikan = facecam. Tokoh game berpindah-pindah.
/// Hasilnya kotak kepala sampai bahu dan bagian cuplikan yang memuatnya.
pub fn settled(frames: &[Vec<Face>]) -> Option<(Cam, f64)> {
    let mid = |c: Cam| (c[0] + c[2] / 2.0, c[1] + c[3] / 2.0);
    let near = |a: Cam, b: Cam| {
        let ((ax, ay), (bx, by)) = (mid(a), mid(b));
        let k = a[2] / b[2];
        (ax - bx).abs() < b[2] * 1.1 && (ay - by).abs() < b[3] * 1.1 && (0.55..1.8).contains(&k)
    };
    // Wajah besar atau di tengah layar bukan kamera kecil di atas game.
    let small = |f: &&Face| {
        let (x, y) = mid(f.at);
        f.at[2] < 0.2 && !((0.33..0.67).contains(&x) && (0.25..0.75).contains(&y))
    };
    let mut best: Option<(f64, Vec<Cam>)> = None;
    for seed in frames.iter().flatten().filter(small) {
        let same: Vec<Face> = frames.iter().filter_map(|l| l.iter().filter(small).filter(|f| near(f.at, seed.at)).max_by(|a, b| a.score.total_cmp(&b.score)).copied()).collect();
        let v = same.iter().map(|f| f.score as f64).sum::<f64>();
        if best.as_ref().is_none_or(|b| v > b.0) {
            best = Some((v, same.iter().map(|f| f.at).collect()));
        }
    }
    let l = best?.1;
    let part = l.len() as f64 / frames.len() as f64;
    if l.len() < 2.min(frames.len()) || part < 0.3 {
        return None;
    }
    let med = |i: usize| {
        let mut v: Vec<f64> = l.iter().map(|c| c[i]).collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let (w, h) = (med(2), med(3));
    let left = l.iter().map(|c| c[0]).fold(f64::MAX, f64::min).max(med(0) - w * 0.5);
    let right = l.iter().map(|c| c[0] + c[2]).fold(0.0, f64::max).min(med(0) + w * 1.5);
    // Kepala, rambut, dan bahu.
    let (x, y) = ((left - w * 0.55).max(0.0), (med(1) - h * 0.45).max(0.0));
    let (r, b) = ((right + w * 0.55).min(1.0), (med(1) + h * 1.6).min(1.0));
    Some(([x, y, r - x, b - y], part))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(x: f64, y: f64) -> Face {
        Face { at: [x, y, 0.05, 0.12], score: 0.9 }
    }

    #[test]
    fn camera_stays_while_characters_move() {
        let frames: Vec<_> = (0..8).map(|i| { let mut l = vec![f(0.1 + i as f64 * 0.09, 0.2)]; if i != 3 { l.push(f(0.86 + (i % 2) as f64 * 0.01, 0.75)) } l }).collect();
        let (c, part) = settled(&frames).unwrap();
        assert!(c[0] > 0.8 && c[0] < 0.86 && c[1] > 0.65 && c[1] + c[3] <= 1.0, "{c:?}");
        assert!(part > 0.8);
    }

    #[test]
    fn full_screen_person_or_one_glimpse_is_not_a_facecam() {
        assert!(settled(&vec![vec![Face { at: [0.35, 0.2, 0.3, 0.5], score: 0.95 }]; 6]).is_none());
        let mut l = vec![vec![]; 8];
        l[2] = vec![f(0.85, 0.7)];
        assert!(settled(&l).is_none());
        assert!(settled(&[]).is_none());
    }

    #[test]
    fn model_loads_and_sees_nothing_in_an_empty_frame() {
        assert!(faces(&vec![40; FRAME.0 * FRAME.1 * 3]).unwrap().is_empty());
    }
}
