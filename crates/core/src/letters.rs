//! Tata letak teks: satu hitungan letak kata dan huruf yang dipakai pratinjau dan render, supaya keduanya sama.

use crate::editor::{Doc, TextItem, TextStyle};
use crate::render::{COMIC, TEXT_MARGIN, ass_escape, ass_time, bgr, clock};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use ttf_parser::Face;

/// (id, nama). Yang berawalan `huruf_` dan `kata_` muncul bergantian.
pub const ANIMS: &[(&str, &str)] = &[
    ("fade", "Fade in"), ("slide", "Slide up"), ("type", "Typewriter"), ("karaoke", "Karaoke"), ("kinetik", "Kinetik"),
    ("huruf_fade", "Fade per huruf"), ("huruf_naik", "Naik per huruf"), ("huruf_pop", "Pop per huruf"),
    ("kata_fade", "Fade per kata"), ("kata_naik", "Naik per kata"), ("kata_pop", "Pop per kata"), ("goyang", "Goyang"),
];

/// Template bawaan: (id, nama, isi contoh, properti).
pub fn templates() -> Vec<Value> {
    let t = |id: &str, name: &str, text: &str, p: Value| json!({"id":id,"name":name,"text":text,"props":p});
    vec![
        t("judul", "Judul", "Judul di sini", json!({"size":120,"color":"#ffffff","pop":true,"outline":true})),
        t("kuning", "Teks kuning", "Kata penting", json!({"size":100,"color":"#ffd60a","pop":true,"outline":true})),
        t("komik", "Komik", "TIDAK MUNGKIN", json!({"size":130,"color":"#ffffff","outline":true,"style":{"font":COMIC,"stroke":10,"shadow":7,"shadow_blur":0,"anim":"kata_pop"}})),
        t("neon", "Neon", "Malam ini", json!({"size":110,"color":"#ffffff","outline":false,"style":{"glow":80,"glow_color":"#36c5f0","anim":"huruf_fade"}})),
        t("gradasi", "Gradasi", "Warna berubah", json!({"size":120,"color":"#ffd60a","outline":true,"style":{"color2":"#ff4d6d"}})),
        t("lengkung", "Melengkung", "Teks melengkung", json!({"size":90,"color":"#ffffff","outline":true,"style":{"curve":45,"spacing":4}})),
        t("label_merah", "Label merah", "BREAKING", json!({"size":74,"color":"#ffffff","outline":false,"style":{"boxed":"#d62828","anim":"slide"}})),
        t("label_putih", "Label putih", "Tahukah kamu", json!({"size":70,"color":"#14100d","outline":false,"style":{"boxed":"#ffffff","round":40,"anim":"fade"}})),
        t("bayangan", "Bayangan lembut", "Cerita hari ini", json!({"size":96,"color":"#ffffff","outline":false,"style":{"shadow":5,"shadow_blur":45,"anim":"kata_naik"}})),
        t("ketik", "Typewriter", "Muncul satu per satu", json!({"size":80,"color":"#ffffff","outline":true,"style":{"anim":"type"}})),
        t("karaoke", "Karaoke", "kata demi kata menyala", json!({"size":84,"color":"#ffffff","outline":true,"style":{"anim":"karaoke"}})),
        t("mundur", "Countdown", "", json!({"size":130,"color":"#ffffff","outline":true,"style":{"timer":"down"}})),
        t("maju", "Stopwatch", "", json!({"size":100,"color":"#ffffff","outline":true,"style":{"timer":"up"}})),
    ]
}

/// Bagian teks yang termasuk gaya, untuk template dan untuk dipakai ke teks lain.
pub fn look_of(t: &TextItem) -> Value {
    let st = TextStyle { times: vec![], accent: vec![], second: String::new(), caption: false, timer: String::new(), x: 0.5, ..t.style.clone() };
    let mut s = serde_json::to_value(st).unwrap_or_default();
    if let Some(m) = s.as_object_mut() {
        ["x", "times", "accent", "second", "caption", "timer"].iter().for_each(|k| { m.remove(*k); });
    }
    json!({"size":t.size,"color":t.color,"opacity":t.opacity,"outline":t.outline,"pop":t.pop,"style":s})
}

// ---------------- ukuran huruf ----------------

/// Ukuran font dalam satuan em.
struct Metrics {
    data: Vec<u8>,
    index: u32,
    /// Tinggi kotak baris menurut mesin render.
    tall: f64,
    /// Jarak garis dasar dari tengah kotak baris.
    base: f64,
}

impl Metrics {
    fn new(data: Vec<u8>, index: u32) -> Option<Self> {
        let f = Face::parse(&data, index).ok()?;
        let up = f.units_per_em() as f64;
        // libass memakai usWinAscent dan usWinDescent; ttf-parser memberi yang kedua sebagai angka negatif.
        let win = f.tables().os2.map(|o| (o.windows_ascender() as f64, -(o.windows_descender() as f64))).filter(|w| w.0 + w.1 > 0.0);
        let (a, d) = win.unwrap_or((f.ascender() as f64, -(f.descender() as f64)));
        let (tall, base) = ((a + d) / up, (a - d) / 2.0 / up);
        (tall > 0.0).then_some(Metrics { data, index, tall, base })
    }

    fn width(&self, f: &Face, s: &str) -> f64 {
        s.chars().map(|c| match f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)) {
            Some(w) => w as f64 / f.units_per_em() as f64,
            None if joined(c) => 0.0,
            // Huruf dari font cadangan: Latin sekitar 0,6 em, aksara lebar dan emoji 1 em.
            None => if (c as u32) < 0x2e80 { 0.6 } else { 1.0 },
        }).sum()
    }
}

fn metrics(family: &str) -> Arc<Metrics> {
    static SEEN: OnceLock<Mutex<HashMap<String, Arc<Metrics>>>> = OnceLock::new();
    let mut m = SEEN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = m.get(family) {
        return x.clone();
    }
    let inter = || Metrics::new(include_bytes!("../assets/Inter-Bold.ttf").to_vec(), 0).expect("font bawaan");
    let x = Arc::new(match family {
        "" | "Inter" => inter(),
        LIGHT => Metrics::new(include_bytes!("../assets/Inter-Regular.ttf").to_vec(), 0).expect("font bawaan"),
        COMIC => Metrics::new(include_bytes!("../assets/Bangers-Regular.ttf").to_vec(), 0).expect("font bawaan"),
        _ => find(family).and_then(|(p, i)| Metrics::new(std::fs::read(p).ok()?, i)).unwrap_or_else(inter),
    });
    m.insert(family.into(), x.clone());
    x
}

/// Berkas font sebuah keluarga; yang tebal didahulukan seperti di render.
fn find(family: &str) -> Option<(PathBuf, u32)> {
    static ALL: OnceLock<Vec<(String, String, PathBuf, u32)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let mut files = vec![];
        crate::emoji::font_dirs().iter().for_each(|d| walk(d, 5, &mut files));
        files.into_iter().flat_map(|p| names(&p).unwrap_or_default().into_iter().map(move |(f, s, i)| (f, s, p.clone(), i))).collect()
    });
    let rank = |s: &str| match s.to_lowercase().as_str() {
        "bold" => 0,
        "regular" | "book" | "normal" | "roman" => 1,
        x if x.contains("italic") || x.contains("oblique") => 3,
        _ => 2,
    };
    all.iter().filter(|x| x.0.eq_ignore_ascii_case(family)).min_by_key(|x| rank(&x.1)).map(|x| (x.2.clone(), x.3))
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    for p in l.flatten().map(|e| e.path()) {
        if p.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, out);
            }
        } else if p.extension().is_some_and(|e| ["ttf", "otf", "ttc", "otc"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
            out.push(p);
        }
    }
}

/// Baca hanya tabel nama, supaya ratusan font tidak perlu dimuat utuh.
fn names(p: &Path) -> Option<Vec<(String, String, u32)>> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut read = |at: u64, n: usize| -> Option<Vec<u8>> {
        let mut b = vec![0; n];
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut b).ok()?;
        Some(b)
    };
    let u16_ = |b: &[u8], i: usize| b.get(i..i + 2).map_or(0, |x| u16::from_be_bytes([x[0], x[1]]) as usize);
    let u32_ = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0, |x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as u64);
    let head = read(0, 12)?;
    let faces: Vec<u64> = if &head[..4] == b"ttcf" {
        let n = (u32_(&head, 8) as usize).min(64);
        let t = read(12, n * 4)?;
        (0..n).map(|i| u32_(&t, i * 4)).collect()
    } else {
        vec![0]
    };
    let mut out = vec![];
    for (i, at) in faces.into_iter().enumerate() {
        let n = u16_(&read(at + 4, 2)?, 0);
        let dir = read(at + 12, n * 16)?;
        let Some(e) = dir.chunks(16).find(|c| &c[..4] == b"name") else { continue };
        let t = read(u32_(e, 8), (u32_(e, 12) as usize).min(1 << 20))?;
        let store = u16_(&t, 4);
        let (mut fam, mut sub) = (vec![], [String::new(), String::new()]);
        for r in t.get(6..)?.chunks(12).take(u16_(&t, 2)) {
            let (plat, id, len, off) = (u16_(r, 0), u16_(r, 6), u16_(r, 8), u16_(r, 10));
            if plat != 3 || ![1, 2, 16, 17].contains(&id) {
                continue;
            }
            let Some(raw) = t.get(store + off..store + off + len) else { continue };
            let s = String::from_utf16_lossy(&raw.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect::<Vec<_>>());
            match id {
                1 | 16 => fam.push((s, id == 16)),
                2 => sub[0] = s,
                _ => sub[1] = s,
            }
        }
        for (s, typo) in fam {
            let style = if typo && !sub[1].is_empty() { &sub[1] } else { &sub[0] };
            out.push((s, style.clone(), i as u32));
        }
    }
    Some(out)
}

// ---------------- tata letak ----------------

/// Satu kata atau satu huruf yang digambar sendiri. Letaknya dari tengah teks, dalam piksel kanvas.
#[derive(Debug, Clone, Serialize)]
pub struct Unit {
    pub t: String,
    pub x: f64,
    pub y: f64,
    /// Putaran searah jarum jam.
    pub r: f64,
    /// Skala terhadap ukuran teks; bahasa kedua lebih kecil.
    pub k: f64,
    /// Mulai tampil dan selesai diucapkan, dari awal teks.
    pub s: f64,
    pub e: f64,
    pub c: String,
    /// Bagian dari bahasa kedua.
    pub sub: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Layout {
    /// Ukuran em dan letak garis dasar dari titik tengah, keduanya piksel.
    pub px: f64,
    pub base: f64,
    pub w: f64,
    pub h: f64,
    /// Kotak latar, sudah termasuk tepinya.
    pub bw: f64,
    pub bh: f64,
    /// Digambar per huruf, jadi garis tepinya ada di lapisan sendiri.
    pub split: bool,
    pub units: Vec<Unit>,
}

const SECOND: f64 = 0.62;
/// Tinggi font mesin render dibanding ukuran di editor.
const TALL: f64 = 1.2;

fn joined(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36f | 0x200c..=0x200d | 0xfe00..=0xfe0f | 0x20d0..=0x20ff | 0x1f3fb..=0x1f3ff | 0xe0100..=0xe01ef)
}

/// Aksara yang hurufnya saling menyambung tidak boleh dipisah.
fn shaped(w: &str) -> bool {
    w.chars().any(|c| matches!(c as u32, 0x590..=0x109f | 0x1780..=0x18af | 0x1a00..=0x1cff | 0xa800..=0xabff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff | 0x200d))
}

fn pieces(w: &str, split: bool) -> Vec<String> {
    if !split || shaped(w) {
        return vec![w.into()];
    }
    let mut out: Vec<String> = vec![];
    for c in w.chars() {
        match out.last_mut() {
            Some(l) if joined(c) => l.push(c),
            _ => out.push(c.into()),
        }
    }
    out
}

fn mix(a: &str, b: &str, k: f64) -> String {
    let (a, b) = (crate::fx::rgb(a), crate::fx::rgb(b));
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * k).round() as u8;
    format!("#{:02x}{:02x}{:02x}", m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

struct Token {
    parts: Vec<(String, f64)>,
    w: f64,
    word: usize,
}

/// Pecah jadi baris yang panjangnya seimbang.
fn wrap(words: Vec<Token>, space: f64, max: f64) -> Vec<Vec<Token>> {
    let count = |limit: f64| {
        let (mut n, mut w) = (1, 0.0);
        for t in &words {
            if w > 0.0 && w + space + t.w > limit {
                (n, w) = (n + 1, t.w);
            } else {
                w += t.w + if w > 0.0 { space } else { 0.0 };
            }
        }
        n
    };
    let n = count(max);
    let (mut lo, mut hi) = (words.iter().map(|t| t.w).fold(0.0, f64::max).min(max), max);
    for _ in 0..if n > 1 { 20 } else { 0 } {
        let m = (lo + hi) / 2.0;
        if count(m) > n { lo = m } else { hi = m }
    }
    let (mut out, mut w) = (vec![vec![]], 0.0);
    for t in words {
        if w > 0.0 && w + space + t.w > hi {
            out.push(vec![]);
            w = 0.0;
        }
        w += t.w + if w > 0.0 { space } else { 0.0 };
        out.last_mut().unwrap().push(t);
    }
    out
}

/// Inter yang tidak ditebalkan.
pub const LIGHT: &str = "Inter Regular";

/// Watermark yang tenang: huruf kecil-kecil berjarak lebar dengan bayangan lembut, bukan teks besar transparan.
/// `x` = tepi kiri pada 0–1; `None` = di tengah.
pub fn watermark(text: &str, dur: f64, size: f64, x: Option<f64>, y: f64, canvas: (u32, u32)) -> TextItem {
    // Nama akun peka huruf, jadi hanya nama merek yang dikapitalkan.
    let text = text.trim();
    let text = if text.contains(['@', '/', '.']) { text.to_string() } else { text.to_uppercase() };
    let style = TextStyle { font: LIGHT.into(), spacing: 24.0, shadow: 6.0, shadow_blur: 35.0, shadow_color: "#000000".into(), ..Default::default() };
    let mut t = TextItem { opacity: 85.0, outline: false, style, ..TextItem::new(text, 0.0, dur, size, y) };
    if let Some(x) = x {
        t.style.x = x + layout(&t, canvas.0).w / 2.0 / canvas.0 as f64;
    }
    t
}

pub fn layout(t: &TextItem, width: u32) -> Layout {
    let st = &t.style;
    let m = metrics(&st.font);
    let face = Face::parse(&m.data, m.index).expect("font sudah diperiksa");
    let px = t.size * TALL / m.tall;
    let base = px * m.base;
    let split = st.timer.is_empty() && (st.spacing != 0.0 || st.curve != 0.0 || !st.color2.is_empty() || st.anim == "type" || st.anim.starts_with("huruf_"));
    let gap = st.spacing / 100.0 * t.size;
    let pitch = t.size * st.line * if !st.accent.is_empty() && !st.caption { 0.95 } else { TALL };
    let max = width as f64 - 2.0 * TEXT_MARGIN;

    // Kumpulkan baris: teks utama, lalu bahasa kedua yang lebih kecil.
    let mut lines: Vec<(Vec<Token>, f64, bool)> = vec![];
    let mut word = 0;
    let text = if st.timer.is_empty() { t.text.as_str() } else { "00:00" };
    let second = if st.timer.is_empty() { st.second.as_str() } else { "" };
    for (src, k, sub) in [(text, 1.0, false), (second, SECOND, true)] {
        for l in src.lines() {
            let words: Vec<Token> = l.split_whitespace().map(|w| {
                let parts: Vec<(String, f64)> = pieces(w, split).into_iter().map(|p| { let w = m.width(&face, &p) * px * k; (p, w) }).collect();
                let w = parts.iter().map(|p| p.1).sum::<f64>() + gap * k * (parts.len() as f64 - 1.0);
                word += 1;
                Token { parts, w: w.max(1.0), word: word - 1 }
            }).collect();
            let space = m.width(&face, " ") * px * k + gap * k * 2.0;
            // Baris kosong yang ditulis pengguna tetap memakan tempat.
            lines.extend(wrap(words, space.max(0.0), max).into_iter().map(|l| (l, k, sub)));
        }
    }
    let tall: f64 = lines.iter().map(|l| pitch * l.1).sum();
    let wide = |l: &(Vec<Token>, f64, bool)| {
        let space = (m.width(&face, " ") * px * l.1 + gap * l.1 * 2.0).max(0.0);
        (l.0.iter().map(|t| t.w).sum::<f64>() + space * (l.0.len() as f64 - 1.0).max(0.0), space)
    };
    let widest = lines.iter().map(|l| wide(l).0).fold(1.0, f64::max);

    // Waktu tiap kata dan huruf.
    let starts = t.word_starts();
    let main = starts.len();
    let letters: usize = lines.iter().filter(|l| !l.2).flat_map(|l| &l.0).map(|t| t.parts.len()).sum();
    let each = (t.dur * 0.6 / letters.max(1) as f64).min(0.06);
    let step = (t.dur * 0.6 / main.max(1) as f64).min(0.14);
    let spoken = st.times.len() == main || st.caption;

    // Lengkungan: lebar baris terpanjang menempati busur sebesar `curve` persen dari setengah lingkaran.
    let arc = st.curve / 100.0 * std::f64::consts::PI;
    let radius = if arc != 0.0 { widest / arc } else { 0.0 };
    let (mut units, mut y, mut n) = (vec![], -tall / 2.0, 0usize);
    for l in &lines {
        let (w, space) = wide(l);
        let cy = y + pitch * l.1 / 2.0;
        y += pitch * l.1;
        let mut x = -w / 2.0;
        for tok in &l.0 {
            for (p, pw) in &tok.parts {
                let cx = x + pw / 2.0;
                x += pw + gap * l.1;
                let (mut ux, mut uy, mut r) = (cx, cy, 0.0);
                if arc != 0.0 {
                    let a = cx / radius;
                    (ux, uy, r) = ((radius - cy) * a.sin(), radius - (radius - cy) * a.cos(), a.to_degrees());
                }
                let (s, e) = if l.2 {
                    (0.0, t.dur)
                } else {
                    let said = starts.get(tok.word).copied().unwrap_or(0.0);
                    let end = starts.get(tok.word + 1).copied().unwrap_or(t.dur);
                    match st.anim.as_str() {
                        "karaoke" => (said, end),
                        "kinetik" => (if tok.word == 0 { 0.0 } else { said }, end),
                        "type" => (n as f64 * each, t.dur),
                        a if a.starts_with("huruf_") => (n as f64 * each, t.dur),
                        a if a.starts_with("kata_") => (if tok.word == 0 { 0.0 } else if spoken { said } else { tok.word as f64 * step }, t.dur),
                        _ => (0.0, t.dur),
                    }
                };
                n += 1;
                let c = if l.2 {
                    if st.second_color.is_empty() { t.color.clone() } else { st.second_color.clone() }
                } else if st.accent.contains(&tok.word) {
                    st.accent_color.clone()
                } else if st.color2.is_empty() {
                    t.color.clone()
                } else {
                    mix(&t.color, &st.color2, (cx / widest + 0.5).clamp(0.0, 1.0))
                };
                units.push(Unit { t: p.clone(), x: ux, y: uy, r, k: l.1, s, e, c, sub: l.2 });
            }
            x += space - gap * l.1;
        }
    }
    // Teks lengkung ditengahkan lagi, lalu semuanya diputar.
    let (mut w, mut h) = (widest, tall.max(1.0));
    if arc != 0.0 && !units.is_empty() {
        let span = |f: fn(&Unit) -> f64| units.iter().map(f).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let ((x0, x1), (y0, y1)) = (span(|u| u.x), span(|u| u.y));
        units.iter_mut().for_each(|u| (u.x, u.y) = (u.x - (x0 + x1) / 2.0, u.y - (y0 + y1) / 2.0));
        (w, h) = (x1 - x0 + t.size, y1 - y0 + pitch);
    }
    let pad = if st.boxed.is_empty() { (0.0, 0.0) } else { (t.size * 0.5, t.size * 0.25) };
    Layout { px, base, bw: w + pad.0, bh: h + pad.1, w, h, split, units }
}

/// Tata letak semua teks untuk pratinjau, per ID.
pub fn all(doc: &Doc) -> Value {
    Value::Object(doc.text.iter().map(|t| (t.id.to_string(), serde_json::to_value(layout(t, doc.w)).unwrap_or_default())).collect())
}

// ---------------- render ----------------

/// Lama masuk untuk fade, slide, dan naik.
const IN: f64 = 0.25;
/// Setengah ayunan goyang, dalam detik, dan sudutnya.
const SWING: (f64, f64) = (0.3, 4.0);

fn hot(color: &str) -> &'static str {
    if color.eq_ignore_ascii_case("#ffd60a") { "#ff3b30" } else { "#ffd60a" }
}

/// Kotak bersudut bulat sebagai gambar vektor ASS.
fn plate(w: f64, h: f64, r: f64) -> String {
    let r = r.min(w / 2.0).min(h / 2.0);
    let c = r * 0.4477;
    format!(
        "m {r:.0} 0 l {a:.0} 0 b {b:.0} 0 {w:.0} {c:.0} {w:.0} {r:.0} l {w:.0} {d:.0} b {w:.0} {e:.0} {b:.0} {h:.0} {a:.0} {h:.0} l {r:.0} {h:.0} b {c:.0} {h:.0} 0 {e:.0} 0 {d:.0} l 0 {r:.0} b 0 {c:.0} {c:.0} 0 {r:.0} 0",
        a = w - r, b = w - c, d = h - r, e = h - c
    )
}

/// Baris-baris `Dialogue` untuk satu teks.
pub fn events(t: &TextItem, i: usize, doc: &Doc) -> String {
    let st = &t.style;
    let l = layout(t, doc.w);
    let (cx, cy) = (st.x * doc.w as f64, t.y * doc.h as f64);
    let (sin, cos) = st.rotation.to_radians().sin_cos();
    let alpha = 255 - (t.opacity * 2.55).round().clamp(0.0, 255.0) as u8;
    let end = t.start + t.dur;
    let whole = ["", "fade", "slide", "karaoke"].contains(&st.anim.as_str());
    let ms = |s: f64| (s * 1000.0).round() as i64;
    let mut out = String::new();
    let mut put = |layer: usize, a: f64, b: f64, tags: &str, body: &str| {
        if b - a >= 0.01 {
            out.push_str(&format!("Dialogue: {},{},{},T,,0,0,0,,{{\\alpha&H{alpha:02X}&{tags}}}{body}\n", i * 4 + layer, ass_time(a), ass_time(b)));
        }
    };
    let fade_in = if st.anim == "fade" || st.anim == "slide" || st.anim.ends_with("_fade") || st.anim.ends_with("_naik") { ms(IN) } else { 0 };
    let fad = |first: bool, last: bool| match (if first { fade_in } else { 0 }, if last && st.fade_out { 250 } else { 0 }) {
        (0, 0) => String::new(),
        (a, b) => format!("\\fad({a},{b})"),
    };
    // Letak akhir dan gerak masuknya.
    let place = |x: f64, y: f64, enter: bool, off: f64| {
        let (ox, oy) = (x * cos - y * sin, x * sin + y * cos);
        let (cx, cy) = (cx + off, cy + off);
        let (x, y) = (cx + ox, cy + oy);
        if enter && st.anim == "slide" {
            format!("\\move({x:.1},{:.1},{x:.1},{y:.1},0,250)", y + t.size)
        } else if enter && st.anim.ends_with("_naik") {
            format!("\\move({x:.1},{:.1},{x:.1},{y:.1},0,250)", y + t.size * 0.6)
        } else if enter && t.pop && whole {
            format!("\\move({:.1},{:.1},{x:.1},{y:.1},0,100)", cx + ox * 0.8, cy + oy * 0.8)
        } else {
            format!("\\pos({x:.1},{y:.1})")
        }
    };
    let pop = |k: f64| if t.pop && whole { format!("\\fscx{0:.0}\\fscy{0:.0}\\t(0,100,\\fscx{1:.0}\\fscy{1:.0})", 80.0 * k, 100.0 * k) } else { String::new() };

    if !st.boxed.is_empty() && !l.units.is_empty() {
        let tags = format!("{}\\frz{:.2}\\bord0\\shad0\\1c&H{}&{}{}\\p1", place(0.0, 0.0, whole, 0.0), -st.rotation, bgr(&st.boxed), pop(1.0), fad(whole, true));
        put(0, t.start, end, &tags, &plate(l.bw, l.bh, st.round / 100.0 * l.bh / 2.0));
    }
    let font = format!("\\fn{}{}{}", if st.font.is_empty() || st.font == LIGHT { "Inter" } else { &st.font }, if st.font == COMIC || st.font == LIGHT { "\\b0" } else { "" }, if st.italic { "\\i1" } else { "" });
    let ink = if st.stroke_color.is_empty() { "#0b0d10" } else { &st.stroke_color };
    let stroke = if t.outline && st.boxed.is_empty() { st.stroke / 100.0 * t.size } else { 0.0 };
    let ticks = if st.timer.is_empty() { 0 } else { t.dur.ceil() as usize };
    for u in &l.units {
        for tick in 0..ticks.max(1) {
            let (mut a, mut b, mut body) = (t.start + if st.anim == "karaoke" { 0.0 } else { u.s }, end, ass_escape(&u.t));
            let (mut first, mut last) = (true, true);
            if ticks > 0 {
                a = t.start + tick as f64;
                b = (a + 1.0).min(end);
                (first, last) = (tick == 0, tick + 1 == ticks);
                body = clock(if st.timer == "down" { t.dur.ceil() - tick as f64 } else { tick as f64 });
            }
            let turn = st.rotation + u.r;
            let mut g = format!("\\frz{:.2}\\fs{:.1}{font}{}", -turn, t.size * TALL * u.k, fad(first, last));
            if first {
                g += &pop(1.0);
            }
            if st.anim.ends_with("_pop") && !u.sub {
                g += "\\fscx1\\fscy1\\t(0,150,\\fscx115\\fscy115)\\t(150,250,\\fscx100\\fscy100)";
            }
            if st.anim == "goyang" {
                g += &format!("\\frz{:.2}", -(turn - SWING.1));
                for k in 0..(t.dur / SWING.0).ceil() as i64 {
                    let to = if k % 2 == 0 { turn + SWING.1 } else { turn - SWING.1 };
                    g += &format!("\\t({},{},\\frz{:.2})", k * ms(SWING.0), (k + 1) * ms(SWING.0), -to);
                }
            }
            // Warna yang berubah mengikuti ucapan; hanya untuk huruf, bukan garis tepi dan bayangan.
            let mut paint = format!("\\1c&H{}&", bgr(&u.c));
            if !u.sub && st.anim == "karaoke" {
                paint = if u.s < 0.005 { format!("\\1c&H{}&", bgr(hot(&t.color))) } else { format!("{paint}\\t({0},{1},\\1c&H{2}&)", ms(u.s), ms(u.s) + 1, bgr(hot(&t.color))) };
                if u.e < t.dur - 0.005 {
                    paint += &format!("\\t({},{},\\1c&H{}&)", ms(u.e), ms(u.e) + 1, bgr(&u.c));
                }
            }
            if !u.sub && st.anim == "kinetik" {
                let len = ms(u.e - u.s).max(1);
                g += "\\fscx55\\fscy55\\t(0,90,\\fscx118\\fscy118)\\t(90,190,\\fscx104\\fscy104)";
                paint = format!("\\1c&H{}&", bgr(hot(&t.color)));
                if u.e < t.dur - 0.005 {
                    g += &format!("\\t({len},{},\\fscx100\\fscy100)", len + 1);
                    paint += &format!("\\t({len},{},\\1c&H{}&)", len + 1, bgr(&u.c));
                }
            }
            let at = place(u.x, u.y, first, 0.0);
            let (bare, g) = (g.clone(), format!("{at}{g}"));
            let flat = |c: &str| format!("\\1c&H{0}&\\3c&H{0}&", bgr(c));
            if st.shadow > 0.0 {
                let d = st.shadow / 100.0 * t.size;
                // Huruf yang digeser, bukan \shad: bayangan libass hilang bila hurufnya transparan dan tanpa garis tepi.
                put(1, a, b, &format!("{}{bare}{}\\bord{stroke:.1}\\blur{:.1}", place(u.x, u.y, first, d), flat(&st.shadow_color), st.shadow_blur / 100.0 * t.size * 0.3), &body);
            }
            if st.glow > 0.0 {
                let k = st.glow / 100.0;
                put(1, a, b, &format!("{g}{}\\bord{:.1}\\blur{:.1}", flat(&st.glow_color), stroke + t.size * 0.09 * k, t.size * 0.16 * k), &body);
            }
            if l.split && stroke > 0.0 {
                put(2, a, b, &format!("{g}{}\\bord{stroke:.1}", flat(ink)), &body);
                put(3, a, b, &format!("{g}\\bord0{paint}"), &body);
            } else {
                put(3, a, b, &format!("{g}\\bord{stroke:.1}\\3c&H{}&{paint}", bgr(ink)), &body);
            }
        }
    }
    out
}

// ---------------- kata ----------------

/// Kata pengisi yang aman dibuang; "eh" dan "ah" sering punya arti, jadi tidak termasuk.
pub fn filler(w: &str) -> bool {
    let w: String = w.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    ["anu", "ehm", "ehem", "uhm", "erm"].contains(&w.as_str())
        || (w.len() >= 2 && (w.chars().all(|c| c == 'e') || w.chars().all(|c| c == 'm')))
        || ["um", "em", "uh", "hm"].iter().any(|p| w.starts_with(p) && w[1..].chars().all(|c| p.ends_with(c)))
}

const COMMON: &str = " yang dan di ke dari ini itu untuk dengan pada adalah juga atau karena kalau jadi sudah udah akan bisa ada saya aku kamu kita kami mereka dia lagi saja aja banget sama tapi terus nya gue gua lu lo kok sih dong deh nih tuh the and you that this with for are was have what your just from they been were not but \
 sangat lebih harus dalam oleh seperti bukan tidak nggak gak enggak mau apa siapa kenapa gimana bagaimana ";

/// Kata yang layak disorot dalam satu baris: angka, huruf besar semua, lalu kata bermakna terpanjang.
pub fn keyword(text: &str) -> Option<usize> {
    let shout = text.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
    let score = |w: &str| {
        let s: String = w.chars().filter(|c| c.is_alphanumeric()).collect();
        let n = s.chars().count();
        if s.chars().any(|c| c.is_numeric()) {
            100 + n
        } else if n < 4 || COMMON.contains(&format!(" {} ", s.to_lowercase())) || filler(&s) {
            0
        } else if !shout && s.chars().all(|c| c.is_uppercase()) {
            60 + n
        } else {
            n
        }
    };
    text.split_whitespace().map(score).enumerate().filter(|x| x.1 > 0).max_by_key(|x| (x.1, usize::MAX - x.0)).map(|x| x.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str, st: TextStyle) -> TextItem {
        TextItem { style: st, ..TextItem::new(s, 0.0, 2.0, 100.0, 0.5) }
    }

    #[test]
    fn metrics_follow_the_renderer() {
        // Diukur dari hasil FFmpeg: H setinggi 122 piksel pada \fs240, garis dasar 66 piksel di bawah tengah.
        let l = layout(&TextItem { size: 200.0, ..text("H", Default::default()) }, 1080);
        assert!((l.px - 167.8).abs() < 0.3 && (l.base - 65.9).abs() < 0.5, "{} {}", l.px, l.base);
        let l = layout(&TextItem { size: 200.0, ..text("H", TextStyle { font: COMIC.into(), ..Default::default() }) }, 1080);
        assert!((l.px - 136.6).abs() < 0.3 && (l.base - 71.4).abs() < 0.5, "{} {}", l.px, l.base);
    }

    #[test]
    fn long_text_wraps_inside_the_canvas_and_stays_centered() {
        let l = layout(&text("satu dua tiga empat lima enam tujuh delapan sembilan sepuluh", Default::default()), 1080);
        assert!(l.w <= 940.0 && l.h > 200.0 && l.units.len() == 10);
        let (a, b) = l.units.iter().fold((0.0f64, 0.0f64), |m, u| (m.0.min(u.y), m.1.max(u.y)));
        assert!((a + b).abs() < 0.01);
        assert!(layout(&text("", Default::default()), 1080).units.is_empty());
    }

    #[test]
    fn letters_curve_and_change_color() {
        let l = layout(&text("ABCDE", TextStyle { curve: 50.0, color2: "#000000".into(), ..Default::default() }), 1080);
        assert!(l.split && l.units.len() == 5);
        let u = &l.units;
        assert!(u[2].y < u[0].y && u[0].r < -20.0 && u[4].r > 20.0 && u[2].r.abs() < 5.0, "{u:?}");
        assert!(u[0].c > u[4].c);
        // Huruf Arab menyambung, jadi katanya tidak dipecah.
        assert_eq!(layout(&text("سلام", TextStyle { spacing: 5.0, ..Default::default() }), 1080).units.len(), 1);
    }

    #[test]
    fn second_language_sits_below_and_smaller() {
        let l = layout(&text("Halo", TextStyle { second: "Hello".into(), second_color: "#ffd60a".into(), ..Default::default() }), 1080);
        assert!(l.units[1].sub && l.units[1].y > l.units[0].y && l.units[1].k < 1.0 && l.units[1].c == "#ffd60a");
    }

    #[test]
    fn words_are_judged() {
        assert!(["ehm", "Hmm,", "eee", "umm", "anu", "mm"].iter().all(|w| filler(w)));
        assert!(["eh", "ah", "emas", "um-ur", "ehsan", "hamil", "e", ""].iter().all(|w| !filler(w)));
        assert_eq!(keyword("aku dapat 500 juta"), Some(2));
        assert_eq!(keyword("dia itu yang di"), None);
        assert_eq!(keyword("lawannya GILA banget"), Some(1));
    }
}
