//! Dokumen edit: satu trek video magnetik, trek audio, dan trek teks. Dipakai bersama oleh auto-kliping,
//! editor timeline di aplikasi, dan kedua renderer. Semua operasi murni; waktu dalam detik.

use crate::fx::{AudioFx, Fx, Transition};
use crate::grade::Grade;
use crate::motion::{self, Anims, Cut, Key, Pose};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const FPS: f64 = 30.0;
pub const MIN_LEN: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    /// Video di tengah dengan latar blur.
    Framed,
    /// Video memenuhi layar.
    Cover,
    /// Hanya latar blur (kartu hook).
    Blur,
    /// Kamera wajah di atas, gameplay di bawah.
    Stacked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoItem {
    pub id: u32,
    /// Kosong = layar hitam (kartu outro).
    pub src: String,
    pub start: f64,
    pub dur: f64,
    /// Titik awal di media sumber.
    pub inp: f64,
    /// Panjang media sumber.
    pub src_dur: f64,
    pub look: Look,
    /// Skala terhadap lebar layar (1 = pas).
    pub zoom: f64,
    /// Letak kamera wajah di sumber untuk `Look::Stacked`: [x, y, lebar, tinggi], 0–1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cam: Option<[f64; 4]>,
    /// Mulai dari skala normal lalu mendekat.
    pub push_in: bool,
    pub gain_db: f64,
    pub muted: bool,
    pub has_audio: bool,
    #[serde(default, skip_serializing_if = "Fx::is_default")]
    pub fx: Fx,
    /// Letak, skala, putaran, dan kepekatan di kanvas; dipakai bila tidak ada keyframe.
    #[serde(default, skip_serializing_if = "Pose::is_default")]
    pub pose: Pose,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<Cut>,
    #[serde(default, skip_serializing_if = "Anims::is_default")]
    pub anims: Anims,
    /// Transisi menuju klip berikutnya.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<Transition>,
    /// Klip dengan nomor grup yang sama dipindah, dipotong, dan dihapus bersama; 0 = sendiri.
    #[serde(default, skip_serializing_if = "none")]
    pub group: u32,
}

impl VideoItem {
    pub fn new(src: String, dur: f64, src_dur: f64, look: Look, has_audio: bool) -> Self {
        VideoItem {
            id: 0, src, start: 0.0, dur, inp: 0.0, src_dur, look, zoom: if look == Look::Framed { 1.2 } else { 1.0 }, cam: None, push_in: false,
            gain_db: 0.0, muted: false, has_audio, fx: Fx::default(), pose: Pose::default(), keys: vec![], cut: None, anims: Anims::default(), transition: None, group: 0,
        }
    }

    /// Panjang bagian sumber yang dipakai.
    pub fn span(&self) -> f64 {
        self.dur * self.fx.speed
    }

    /// Waktu sumber yang tampil pada `off` detik setelah awal klip.
    pub fn source_at(&self, off: f64) -> f64 {
        let u = self.span() * self.fx.warp((off / self.dur).clamp(0.0, 1.0));
        self.inp + if self.fx.reverse { self.span() - u } else { u }
    }

    /// Letak satu waktu sumber di timeline, untuk klip yang tidak diputar mundur.
    pub fn place(&self, t: f64) -> f64 {
        self.start + self.dur * self.fx.unwarp(((t - self.inp) / self.span()).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioItem {
    pub id: u32,
    pub src: String,
    pub start: f64,
    pub dur: f64,
    pub inp: f64,
    pub src_dur: f64,
    pub gain_db: f64,
    #[serde(default, skip_serializing_if = "AudioFx::is_default")]
    pub fx: AudioFx,
    /// Pelankan otomatis saat ada suara di klip video.
    #[serde(default)]
    pub duck: bool,
    /// Klip dengan nomor grup yang sama dipindah, dipotong, dan dihapus bersama; 0 = sendiri.
    #[serde(default, skip_serializing_if = "none")]
    pub group: u32,
}

impl AudioItem {
    pub fn new(src: String, start: f64, dur: f64) -> Self {
        AudioItem { id: 0, src, start, dur, inp: 0.0, src_dur: dur, gain_db: 0.0, fx: AudioFx::default(), duck: false, group: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextItem {
    pub id: u32,
    pub text: String,
    pub start: f64,
    pub dur: f64,
    pub size: f64,
    pub color: String,
    /// Garis tengah teks, 0–1 dari tinggi layar.
    pub y: f64,
    pub opacity: f64,
    pub outline: bool,
    pub pop: bool,
    #[serde(default, skip_serializing_if = "TextStyle::is_default")]
    pub style: TextStyle,
    /// Klip dengan nomor grup yang sama dipindah, dipotong, dan dihapus bersama; 0 = sendiri.
    #[serde(default, skip_serializing_if = "none")]
    pub group: u32,
}

impl TextItem {
    pub fn new(text: impl Into<String>, start: f64, dur: f64, size: f64, y: f64) -> Self {
        TextItem {
            id: 0, text: text.into(), start, dur, size, color: "#ffffff".into(), y, opacity: 100.0, outline: true, pop: false, style: TextStyle::default(), group: 0,
        }
    }
}

/// Gaya teks tambahan di luar gaya klip otomatis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    /// Garis tengah mendatar, 0–1 dari lebar layar.
    pub x: f64,
    pub font: String,
    pub italic: bool,
    /// Warna kotak di belakang teks; kosong = tanpa kotak.
    pub boxed: String,
    pub rotation: f64,
    /// "", fade, slide, type, karaoke, kinetik
    pub anim: String,
    /// Saat tiap kata terucap, dihitung dari awal teks; kosong = dibagi menurut panjang kata.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub times: Vec<f64>,
    /// Urutan kata yang diberi warna merah.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accent: Vec<usize>,
    pub fade_out: bool,
    /// "", down, up — teks diganti hitungan waktu.
    pub timer: String,
    /// Bagian dari takarir, supaya gayanya bisa diubah sekaligus.
    pub caption: bool,
    /// Tebal garis tepi, persen dari ukuran teks; dipakai saat `outline` menyala.
    pub stroke: f64,
    pub stroke_color: String,
    /// Jarak bayangan, persen dari ukuran teks; 0 = tanpa bayangan.
    pub shadow: f64,
    pub shadow_blur: f64,
    pub shadow_color: String,
    pub glow: f64,
    pub glow_color: String,
    /// Warna ujung kanan gradasi; kosong = satu warna.
    pub color2: String,
    /// Jarak antarhuruf, persen dari ukuran teks.
    pub spacing: f64,
    /// Pengali jarak antarbaris.
    pub line: f64,
    /// Lengkungan, -100 sampai 100; positif = melengkung ke atas.
    pub curve: f64,
    /// Kebulatan sudut kotak latar, 0-100.
    pub round: f64,
    pub accent_color: String,
    /// Baris bahasa kedua di bawah teks utama.
    pub second: String,
    pub second_color: String,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            x: 0.5, font: String::new(), italic: false, boxed: String::new(), rotation: 0.0, anim: String::new(), times: vec![], accent: vec![], fade_out: false,
            timer: String::new(), caption: false, stroke: 7.0, stroke_color: String::new(), shadow: 0.0, shadow_blur: 30.0, shadow_color: "#000000".into(),
            glow: 0.0, glow_color: "#ff8745".into(), color2: String::new(), spacing: 0.0, line: 1.0, curve: 0.0, round: 0.0, accent_color: "#ff1f1f".into(),
            second: String::new(), second_color: String::new(),
        }
    }
}

impl TextItem {
    /// Awal tiap kata, dari awal teks.
    pub fn word_starts(&self) -> Vec<f64> {
        let words: Vec<usize> = self.text.split_whitespace().map(|w| w.chars().count()).collect();
        if self.style.times.len() == words.len() {
            return self.style.times.iter().map(|t| t.clamp(0.0, self.dur)).collect();
        }
        let total = words.iter().sum::<usize>().max(1) as f64;
        words.iter().scan(0.0, |at, n| { let t = *at; *at += self.dur * *n as f64 / total; Some(t) }).collect()
    }
}

impl TextStyle {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// Gaya yang hanya bisa digambar mesin FFmpeg.
    fn plain(&self) -> bool {
        TextStyle { caption: false, ..self.clone() }.is_default()
    }
}

/// Gambar, video, atau bentuk di atas video utama. Ukuran dan posisi relatif terhadap kanvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overlay {
    pub id: u32,
    pub src: String,
    pub video: bool,
    /// Bentuk yang digambar aplikasi; `src` berisi hasil gambarnya.
    pub shape: String,
    pub color: String,
    pub start: f64,
    pub dur: f64,
    pub inp: f64,
    pub src_dur: f64,
    /// Lebar / tinggi.
    pub aspect: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub rotation: f64,
    pub opacity: f64,
    /// "", round, circle
    pub mask: String,
    /// Warna layar hijau yang dihapus; kosong = tidak ada.
    pub key: String,
    /// "", fade, slide
    pub anim: String,
    /// Bergerak ke [x, y, w] sampai akhir klip.
    pub to: Option<[f64; 3]>,
    /// Keyframe; bila ada, menggantikan letak tetap dan `to`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut: Option<Cut>,
    pub gain_db: f64,
    pub muted: bool,
    pub has_audio: bool,
    /// Bagian yang dibuang dari kiri, atas, kanan, bawah (0–0,9). `aspect` tetap milik gambar utuh.
    pub crop: [f64; 4],
    pub flip_h: bool,
    pub flip_v: bool,
    /// Mode campuran dengan gambar di bawahnya; kosong = biasa.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub blend: String,
    #[serde(skip_serializing_if = "Anims::is_default")]
    pub anims: Anims,
    /// `src` adalah GIF beranimasi yang diulang terus.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gif: bool,
    /// Klip dengan nomor grup yang sama dipindah, dipotong, dan dihapus bersama; 0 = sendiri.
    #[serde(skip_serializing_if = "none")]
    pub group: u32,
    /// Adjustment layer: tidak punya gambar sendiri, mewarnai semua yang ada di bawahnya.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adjust: bool,
    #[serde(skip_serializing_if = "Grade::is_default")]
    pub grade: Grade,
}

impl Overlay {
    /// Lebar / tinggi setelah dipotong.
    pub fn shown_aspect(&self) -> f64 {
        let c = self.crop;
        self.aspect * (1.0 - c[0] - c[2]).max(0.05) / (1.0 - c[1] - c[3]).max(0.05)
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Overlay {
            id: 0, src: String::new(), video: false, shape: String::new(), color: "#ffd60a".into(), start: 0.0, dur: 3.0, inp: 0.0, src_dur: 1e6,
            aspect: 1.0, x: 0.5, y: 0.5, w: 0.4, rotation: 0.0, opacity: 100.0, mask: String::new(), key: String::new(), anim: String::new(),
            to: None, keys: vec![], cut: None, gain_db: 0.0, muted: false, has_audio: false,
            crop: [0.0; 4], flip_h: false, flip_v: false, blend: String::new(), anims: Anims::default(), gif: false, group: 0, adjust: false, grade: Grade::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doc {
    pub video: Vec<VideoItem>,
    pub overlay: Vec<Overlay>,
    pub audio: Vec<AudioItem>,
    pub text: Vec<TextItem>,
    pub markers: Vec<f64>,
    pub w: u32,
    pub h: u32,
    pub next_id: u32,
    #[serde(skip_serializing_if = "Tracks::is_default")]
    pub tracks: Tracks,
    /// Kerasnya hasil akhir, lihat `sound::LOUDS`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub loudness: String,
    /// Garis bantu di pratinjau; tidak ikut dirender.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<Guide>,
}

/// Keadaan satu trek. Suara dari trek yang tidak disolo ikut diam selama ada trek yang disolo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub lock: bool,
    pub hide: bool,
    pub mute: bool,
    pub solo: bool,
    /// Mixer: ditambahkan ke volume semua klip di track ini.
    pub gain_db: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tracks {
    pub video: Track,
    pub overlay: Track,
    pub audio: Track,
    pub text: Track,
}

impl Tracks {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn get(&self, kind: Kind) -> Track {
        match kind {
            Kind::Video => self.video,
            Kind::Overlay => self.overlay,
            Kind::Audio => self.audio,
            Kind::Text => self.text,
        }
    }

    pub fn silent(&self, kind: Kind) -> bool {
        let t = self.get(kind);
        t.mute || (!t.solo && [self.video, self.overlay, self.audio].iter().any(|x| x.solo))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    /// 0–1 dari lebar atau tinggi kanvas.
    pub at: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Video,
    Overlay,
    Audio,
    Text,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Video => "Video",
            Kind::Overlay => "Overlay",
            Kind::Audio => "Audio",
            Kind::Text => "Teks",
        }
    }
}

fn none(g: &u32) -> bool {
    *g == 0
}

impl Default for Doc {
    fn default() -> Self {
        Doc { video: vec![], overlay: vec![], audio: vec![], text: vec![], markers: vec![], w: 1080, h: 1920, next_id: 0, loudness: String::new(), tracks: Tracks::default(), guides: vec![] }
    }
}


fn color(s: &str) -> Result<String> {
    if s.len() != 7 || !s.starts_with('#') || !s[1..].chars().all(|x| x.is_ascii_hexdigit()) {
        bail!("warna harus seperti #ffd60a");
    }
    Ok(s.to_lowercase())
}

/// Timpa kolom yang dikenal saja; tipe yang salah menghasilkan galat.
fn patch<T: Serialize + serde::de::DeserializeOwned>(cur: &T, p: &Value) -> Result<T> {
    let mut v = serde_json::to_value(cur)?;
    if let (Some(o), Some(n)) = (v.as_object_mut(), p.as_object()) {
        o.extend(n.iter().map(|(k, x)| (k.clone(), x.clone())));
    }
    serde_json::from_value(v).context("nilai tidak valid")
}

/// Bulatkan ke batas frame.
pub fn snap(t: f64) -> f64 {
    (t.max(0.0) * FPS).round() / FPS
}

impl Doc {
    pub fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    pub fn duration(&self) -> f64 {
        let v = self.video.iter().map(|x| x.start + x.dur);
        let a = self.audio.iter().map(|x| x.start + x.dur);
        let o = self.overlay.iter().map(|x| x.start + x.dur);
        v.chain(a).chain(o).chain(self.text.iter().map(|x| x.start + x.dur)).fold(0.0, f64::max)
    }

    pub fn video_end(&self) -> f64 {
        self.video.last().map(|v| v.start + v.dur).unwrap_or(0.0)
    }

    pub fn push_video(&mut self, mut v: VideoItem) -> u32 {
        v.id = self.id();
        v.start = self.video_end();
        v.dur = snap(v.dur);
        self.video.push(v);
        self.next_id
    }

    pub fn push_text(&mut self, mut t: TextItem) -> u32 {
        t.id = self.id();
        t.start = snap(t.start);
        t.dur = snap(t.dur).max(1.0 / FPS);
        self.text.push(t);
        self.next_id
    }

    /// Trek video selalu rapat tanpa celah.
    pub(crate) fn repack(&mut self) {
        let mut at = 0.0;
        for v in &mut self.video {
            v.start = at;
            at = snap(at + v.dur);
        }
    }

    /// Hapus rentang `[a,b]` dari trek audio dan teks lalu geser isinya ke kiri.
    pub(crate) fn ripple_out(&mut self, a: f64, b: f64) {
        let d = b - a;
        // (awal baru, panjang baru, tambahan titik masuk)
        let cut = |s: f64, len: f64| -> Option<(f64, f64, f64)> {
            let e = s + len;
            if e <= a + 1e-6 {
                Some((s, len, 0.0))
            } else if s >= b - 1e-6 {
                Some((s - d, len, 0.0))
            } else {
                let keep = (a - s).max(0.0) + (e - b).max(0.0);
                (keep >= MIN_LEN).then(|| (s.min(a), keep, if s >= a { b - s } else { 0.0 }))
            }
        };
        let locked = self.tracks;
        self.audio.retain_mut(|x| locked.audio.lock || match cut(x.start, x.dur) {
            // Audio yang menutupi seluruh potongan dibiarkan utuh (musik latar, suara pengisi).
            Some(_) if x.start < a && x.start + x.dur > b => true,
            Some((s, l, off)) => {
                (x.start, x.dur, x.inp) = (snap(s), snap(l), x.inp + off);
                true
            }
            None => false,
        });
        self.overlay.retain_mut(|x| locked.overlay.lock || match cut(x.start, x.dur) {
            Some(_) if x.start < a && x.start + x.dur > b => true,
            Some((s, l, off)) => {
                (x.start, x.dur, x.inp) = (snap(s), snap(l), x.inp + off);
                true
            }
            None => false,
        });
        self.markers.retain(|m| *m < a || *m > b);
        for m in self.markers.iter_mut().filter(|m| **m > b) {
            *m -= d;
        }
        self.text.retain_mut(|x| locked.text.lock || match cut(x.start, x.dur) {
            Some((s, l, _)) => {
                (x.start, x.dur) = (snap(s), snap(l));
                true
            }
            None => false,
        });
    }

    fn ripple_in(&mut self, at: f64, d: f64) {
        let l = self.tracks;
        for s in self.audio.iter_mut().filter(|_| !l.audio.lock).map(|x| &mut x.start)
            .chain(self.text.iter_mut().filter(|_| !l.text.lock).map(|x| &mut x.start))
            .chain(self.overlay.iter_mut().filter(|_| !l.overlay.lock).map(|x| &mut x.start))
            .chain(self.markers.iter_mut())
        {
            if *s >= at - 1e-6 {
                *s = snap(*s + d);
            }
        }
    }

    pub(crate) fn split_one(&mut self, id: u32, t: f64) -> Result<u32> {
        let t = snap(t);
        let ok = |s: f64, d: f64| t - s >= MIN_LEN - 1e-6 && s + d - t >= MIN_LEN - 1e-6;
        macro_rules! split {
            ($track:ident, |$b:ident, $off:ident| $adj:expr, |$a:ident, $rest:ident| $left:expr) => {
                if let Some(i) = self.$track.iter().position(|x| x.id == id) {
                    let (s, d) = (self.$track[i].start, self.$track[i].dur);
                    if !ok(s, d) {
                        bail!("letakkan garis waktu di tengah klip untuk memotong");
                    }
                    let nid = self.id();
                    let $off = t - s;
                    let mut $b = self.$track[i].clone();
                    self.$track[i].dur = $off;
                    ($b.id, $b.start, $b.dur) = (nid, t, d - $off);
                    $adj;
                    let ($a, $rest) = (&mut self.$track[i], d - $off);
                    #[allow(clippy::no_effect)]
                    {
                        $left;
                    }
                    self.$track.insert(i + 1, $b);
                    return Ok(nid);
                }
            };
        }
        split!(video, |b, off| {
            let whole = b.fx.clone();
            let (dur, u) = (off + b.dur, off / (off + b.dur));
            let used = dur * whole.speed * whole.warp(u);
            if !whole.reverse {
                b.inp += used;
            }
            b.fx = whole.split_ramp(u).1;
            b.anims.enter.clear();
            b.push_in = false;
            b.fx.fade_in = 0.0;
            motion::shift(&mut b.keys, -off);
            b.fx.sound.shift(-off);
        }, |a, rest| {
            // Klip mundur memutar akhir sumber lebih dulu.
            let whole = a.fx.clone();
            let (dur, u) = (a.dur + rest, a.dur / (a.dur + rest));
            if whole.reverse {
                a.inp += dur * whole.speed * (1.0 - whole.warp(u));
            }
            a.fx = whole.split_ramp(u).0;
            a.anims.exit.clear();
            a.transition = None;
            a.fx.fade_out = 0.0;
        });
        split!(overlay, |b, off| {
            b.inp += off;
            b.anim.clear();
            b.anims.enter.clear();
            motion::shift(&mut b.keys, -off);
        }, |_a, _r| ());
        split!(audio, |b, off| {
            b.inp += off;
            b.fx.fade_in = 0.0;
            b.fx.sound.shift(-off);
        }, |a, _r| a.fx.fade_out = 0.0);
        split!(text, |b, _off| { b.pop = false; b.style.times.clear() }, |_a, _r| ());
        bail!("klip tidak ditemukan")
    }

    pub(crate) fn delete_one(&mut self, id: u32) -> Result<()> {
        if let Some(i) = self.video.iter().position(|x| x.id == id) {
            let v = self.video.remove(i);
            self.ripple_out(v.start, v.start + v.dur);
            self.repack();
            return Ok(());
        }
        let n = self.audio.len() + self.text.len() + self.overlay.len();
        self.audio.retain(|x| x.id != id);
        self.text.retain(|x| x.id != id);
        self.overlay.retain(|x| x.id != id);
        if n == self.audio.len() + self.text.len() + self.overlay.len() {
            bail!("klip tidak ditemukan");
        }
        Ok(())
    }

    pub(crate) fn trim_one(&mut self, id: u32, left: bool, t: f64) -> Result<()> {
        // Boleh negatif: tepi kiri klip pertama ditarik ke luar untuk memunculkan isi sebelumnya.
        let t = (t * FPS).round() / FPS;
        if let Some(i) = self.video.iter().position(|x| x.id == id) {
            let v = &mut self.video[i];
            let (s, e) = (v.start, v.start + v.dur);
            let r = v.fx.speed;
            // Sisa sumber sebelum dan sesudah bagian yang dipakai, dalam detik garis waktu.
            let (before, after) = (v.inp / r, ((v.src_dur - v.inp - v.span()) / r).max(0.0));
            let (head, tail) = match (v.src.is_empty(), v.fx.reverse) {
                (true, _) => (0.0, f64::INFINITY),
                (_, false) => (before, after),
                (_, true) => (after, before),
            };
            let (a, b) = if left {
                let n = t.clamp(s - head, e - MIN_LEN);
                if !v.fx.reverse {
                    v.inp = (v.inp + (n - s) * r).max(0.0);
                }
                v.dur = e - n;
                motion::shift(&mut v.keys, s - n);
                v.fx.sound.shift(s - n);
                (s, n)
            } else {
                let n = t.clamp(s + MIN_LEN, e + tail);
                if v.fx.reverse {
                    v.inp = (v.inp + (e - n) * r).max(0.0);
                }
                v.dur = n - s;
                (n, e)
            };
            if b > a {
                self.ripple_out(a, b);
            } else if a > b {
                self.ripple_in(if left { s } else { e }, a - b);
            }
            self.repack();
            return Ok(());
        }
        if let Some(x) = self.audio.iter_mut().find(|x| x.id == id) {
            let e = x.start + x.dur;
            if left {
                let n = t.clamp((x.start - x.inp).max(0.0), e - MIN_LEN);
                x.inp += n - x.start;
                x.fx.sound.shift(x.start - n);
                x.start = n;
                x.dur = e - n;
            } else {
                x.dur = (t - x.start).clamp(MIN_LEN, x.src_dur - x.inp);
            }
            return Ok(());
        }
        if let Some(x) = self.overlay.iter_mut().find(|x| x.id == id) {
            let e = x.start + x.dur;
            let still = !x.video;
            if left {
                let n = t.clamp(if still { 0.0 } else { (x.start - x.inp).max(0.0) }, e - MIN_LEN);
                x.inp = if still { 0.0 } else { x.inp + n - x.start };
                motion::shift(&mut x.keys, x.start - n);
                (x.start, x.dur) = (n, e - n);
            } else {
                x.dur = (t - x.start).clamp(MIN_LEN, x.src_dur - x.inp);
            }
            return Ok(());
        }
        let x = self.text.iter_mut().find(|x| x.id == id).context("klip tidak ditemukan")?;
        let e = x.start + x.dur;
        if left {
            x.start = t.clamp(0.0, e - MIN_LEN);
            x.dur = e - x.start;
        } else {
            x.dur = (t - x.start).max(MIN_LEN);
        }
        Ok(())
    }

    pub(crate) fn move_one(&mut self, id: u32, t: f64) -> Result<()> {
        if let Some(i) = self.video.iter().position(|x| x.id == id) {
            // Tepi yang memimpin gerakan harus melewati tengah klip tetangga.
            let v = self.video.remove(i);
            let edge = if t < v.start { t } else { t + v.dur };
            let j = self.video.iter().filter(|x| x.start + x.dur / 2.0 < edge).count();
            self.video.insert(j, v);
            self.repack();
            return Ok(());
        }
        let t = snap(t);
        if let Some(x) = self.audio.iter_mut().find(|x| x.id == id) {
            x.start = t;
        } else if let Some(x) = self.overlay.iter_mut().find(|x| x.id == id) {
            x.start = t;
        } else {
            self.text.iter_mut().find(|x| x.id == id).context("klip tidak ditemukan")?.start = t;
        }
        Ok(())
    }

    /// Pisahkan suara dari klip video agar bisa dipotong sendiri.
    pub fn detach_audio(&mut self, id: u32) -> Result<u32> {
        let i = self.video.iter().position(|x| x.id == id).context("pilih klip video")?;
        let v = self.video[i].clone();
        if !v.has_audio || v.muted {
            bail!("klip ini tidak punya suara untuk dipisahkan");
        }
        if v.fx.speed != 1.0 || v.fx.reverse || !v.fx.ramp.is_empty() {
            bail!("kembalikan speed klip ke 1x dulu sebelum memisahkan audionya");
        }
        self.video[i].muted = true;
        let nid = self.id();
        self.audio.push(AudioItem { id: nid, inp: v.inp, src_dur: v.src_dur, gain_db: v.gain_db, fx: v.fx.audio(), ..AudioItem::new(v.src, v.start, v.dur) });
        Ok(nid)
    }

    /// Sisipkan video di batas klip terdekat dengan `at`.
    pub fn insert_video(&mut self, mut v: VideoItem, at: f64) -> u32 {
        v.id = self.id();
        v.dur = snap(v.dur);
        let j = self.video.iter().position(|x| at < x.start + x.dur / 2.0).unwrap_or(self.video.len());
        let t = self.video.get(j).map(|x| x.start).unwrap_or(self.video_end());
        self.ripple_in(t, v.dur);
        self.video.insert(j, v);
        self.repack();
        self.next_id
    }

    /// Duplikat klip tepat setelah aslinya.
    pub fn duplicate(&mut self, id: u32) -> Result<u32> {
        if let Some(i) = self.video.iter().position(|x| x.id == id) {
            let mut v = self.video[i].clone();
            v.id = self.id();
            self.ripple_in(self.video[i].start + v.dur, v.dur);
            self.video.insert(i + 1, v);
            self.repack();
            return Ok(self.next_id);
        }
        macro_rules! dup {
            ($t:ident) => {
                if let Some(mut x) = self.$t.iter().find(|x| x.id == id).cloned() {
                    x.id = self.id();
                    x.start = snap(x.start + x.dur);
                    self.$t.push(x);
                    return Ok(self.next_id);
                }
            };
        }
        dup!(overlay);
        dup!(audio);
        dup!(text);
        bail!("klip tidak ditemukan")
    }

    /// Terapkan efek atau transisi satu klip ke semua klip video.
    pub fn apply_to_all(&mut self, id: u32, transition: bool) -> Result<()> {
        let v = self.video.iter().find(|x| x.id == id).context("pilih klip video")?.clone();
        for x in self.video.iter_mut().filter(|x| x.id != id && !x.src.is_empty()) {
            if transition {
                x.transition = v.transition.clone();
            } else {
                // Kecepatan, arah, potongan gambar, dan suara tetap milik masing-masing klip.
                x.fx = Fx { denoise: x.fx.denoise, voice: x.fx.voice, eq: x.fx.eq.clone(), sound: x.fx.sound.clone(), speed: x.fx.speed, ramp: x.fx.ramp.clone(), reverse: x.fx.reverse, crop: x.fx.crop, fade_in: x.fx.fade_in, fade_out: x.fx.fade_out, ..v.fx.clone() };
            }
        }
        Ok(())
    }

    /// Buang rentang waktu dari semua trek (dipakai untuk jeda hening).
    pub fn cut_range(&mut self, a: f64, b: f64) -> Result<()> {
        let (a, b) = (snap(a), snap(b));
        for t in [a, b] {
            if let Some(v) = self.video.iter().find(|v| t > v.start + MIN_LEN && t < v.start + v.dur - MIN_LEN).map(|v| v.id) {
                self.split(v, t)?;
            }
        }
        let ids: Vec<u32> = self.video.iter().filter(|v| v.start >= a - MIN_LEN && v.start + v.dur <= b + MIN_LEN).map(|v| v.id).collect();
        for id in ids {
            self.delete(id)?;
        }
        Ok(())
    }

    /// Fitur yang tidak punya padanan di jalur FilmCraft kita.
    pub fn needs_ffmpeg(&self) -> bool {
        !self.tracks.is_default() || !self.overlay.is_empty() || self.video.iter().any(|v| v.look == Look::Stacked || motion::moves(v)) || self.text.iter().any(|t| !t.style.plain()) || self.audio.iter().any(|a| a.duck || !a.fx.is_default()) || !self.loudness.is_empty() || self.video.iter().any(|v| v.fx.picture() != v.fx)
    }

    /// Ubah properti yang boleh diedit pengguna.
    pub fn set(&mut self, id: u32, p: &Value) -> Result<()> {
        let f = |k: &str, lo: f64, hi: f64| p[k].as_f64().map(|x| x.clamp(lo, hi));
        let b = |k: &str| p[k].as_bool();
        let mut ripple = None;
        if let Some(v) = self.video.iter_mut().find(|x| x.id == id) {
            v.gain_db = f("gain_db", -60.0, 20.0).unwrap_or(v.gain_db);
            v.zoom = f("zoom", 1.0, 4.0).unwrap_or(v.zoom);
            v.muted = b("muted").unwrap_or(v.muted);
            v.push_in = b("push_in").unwrap_or(v.push_in);
            if let Some(l) = p.get("look") {
                v.look = serde_json::from_value(l.clone())?;
                if v.look == Look::Stacked && v.cam.is_none() {
                    v.cam = crate::facecam::from_corner("kanan_bawah");
                    v.zoom = 1.0;
                }
            }
            if let Some(c) = p.get("cam") {
                v.cam = Some(crate::facecam::checked(serde_json::from_value(c.clone())?).context("letak wajah di luar gambar")?);
            }
            if let Some(x) = p.get("fx") {
                let mut n: Fx = patch(&v.fx, &without(x, "grade"))?;
                if let Some(g) = x.get("grade") {
                    n.grade = new_grade(&v.fx.grade, g)?;
                }
                let mut n = n.checked()?;
                if n.speed != v.fx.speed {
                    n.sound.curve.iter_mut().for_each(|k| k[0] *= v.fx.speed / n.speed);
                    v.keys.iter_mut().for_each(|k| k.t *= v.fx.speed / n.speed);
                    let (old, dur) = (v.dur, snap(v.span() / n.speed).max(MIN_LEN));
                    v.dur = dur;
                    ripple = Some((v.start + old, dur - old));
                }
                v.fx = n;
            }
            if let Some(x) = p.get("pose") {
                let u = p["at"].as_f64().map(|t| t - v.start);
                match u.filter(|_| !v.keys.is_empty()) {
                    Some(u) => {
                        let now = motion::at(&v.keys, u).unwrap_or(v.pose);
                        motion::put(&mut v.keys, snap(u), patch(&now, x)?);
                    }
                    None => v.pose = patch::<Pose>(&v.pose, x)?.checked(),
                }
            }
            if let Some(x) = p.get("anims") {
                v.anims = patch::<Anims>(&v.anims, x)?.checked()?;
            }
            if let Some(c) = p.get("cut") {
                v.cut = new_cut(&v.cut, c)?;
            }
            if let Some(t) = p.get("transition") {
                v.transition = serde_json::from_value::<Option<Transition>>(t.clone())?.map(Transition::checked).transpose()?;
            }
        } else if let Some(a) = self.audio.iter_mut().find(|x| x.id == id) {
            a.gain_db = f("gain_db", -60.0, 20.0).unwrap_or(a.gain_db);
            a.duck = b("duck").unwrap_or(a.duck);
            if let Some(x) = p.get("fx") {
                a.fx = patch::<AudioFx>(&a.fx, x)?.checked()?;
            }
        } else if let Some(o) = self.overlay.iter_mut().find(|x| x.id == id) {
            // Waktu, sumber, dan ID hanya berubah lewat operasi garis waktu.
            let mut safe = p.clone();
            if let Some(m) = safe.as_object_mut() {
                for k in ["id", "src", "video", "start", "dur", "inp", "src_dur", "aspect", "has_audio", "keys", "cut", "at", "group", "gif", "adjust", "grade"] {
                    m.remove(k);
                }
            }
            let mut n: Overlay = patch(o, &safe)?;
            n.color = color(&n.color)?;
            n.anims = n.anims.checked()?;
            if !n.blend.is_empty() && !crate::fx::BLENDS.iter().any(|b| b.0 == n.blend) {
                bail!("blend mode '{}' tidak dikenal", n.blend);
            }
            if !n.key.is_empty() {
                n.key = color(&n.key)?;
            }
            (n.x, n.y, n.w) = (n.x.clamp(-0.5, 1.5), n.y.clamp(-0.5, 1.5), n.w.clamp(0.02, 3.0));
            n.to = n.to.map(|t| [t[0].clamp(-0.5, 1.5), t[1].clamp(-0.5, 1.5), t[2].clamp(0.02, 3.0)]);
            (n.opacity, n.gain_db, n.rotation) = (n.opacity.clamp(0.0, 100.0), n.gain_db.clamp(-60.0, 20.0), n.rotation.clamp(-360.0, 360.0));
            n.crop = n.crop.map(|c| c.clamp(0.0, 0.9));
            if n.crop[0] + n.crop[2] > 0.9 || n.crop[1] + n.crop[3] > 0.9 {
                bail!("potongan gambar terlalu besar");
            }
            if let Some(c) = p.get("cut") {
                n.cut = new_cut(&o.cut, c)?;
            }
            if n.adjust {
                (n.x, n.y, n.w, n.rotation, n.crop) = (0.5, 0.5, 1.0, 0.0, [0.0; 4]);
                n.blend.clear();
                (n.anims, n.to) = (Anims::default(), None);
                n.anim.clear();
                if let Some(g) = p.get("grade") {
                    n.grade = new_grade(&o.grade, g)?;
                }
            }
            if !o.keys.is_empty() && ["x", "y", "w", "rotation", "opacity"].iter().any(|k| p.get(k).is_some()) {
                let u = snap(p["at"].as_f64().unwrap_or(o.start) - o.start);
                let mut q = motion::at(&o.keys, u).unwrap_or(o.pose());
                for (k, d) in [("x", &mut q.x), ("y", &mut q.y), ("w", &mut q.s), ("rotation", &mut q.r), ("opacity", &mut q.o)] {
                    *d = p[k].as_f64().unwrap_or(*d);
                }
                motion::put(&mut n.keys, u, q);
            }
            *o = n;
        } else {
            let t = self.text.iter_mut().find(|x| x.id == id).context("klip tidak ditemukan")?;
            if let Some(s) = p["text"].as_str() {
                t.text = s.chars().take(300).collect();
            }
            t.size = f("size", 20.0, 260.0).unwrap_or(t.size);
            t.y = f("y", 0.05, 0.95).unwrap_or(t.y);
            t.opacity = f("opacity", 0.0, 100.0).unwrap_or(t.opacity);
            t.outline = b("outline").unwrap_or(t.outline);
            t.pop = b("pop").unwrap_or(t.pop);
            if let Some(c) = p["color"].as_str() {
                t.color = color(c)?;
            }
            if let Some(x) = p.get("style") {
                let mut n: TextStyle = patch(&t.style, x)?;
                n.x = n.x.clamp(0.0, 1.0);
                n.rotation = n.rotation.clamp(-180.0, 180.0);
                n.font.retain(|c| c.is_alphanumeric() || c == ' ' || c == '-');
                for c in [&mut n.boxed, &mut n.stroke_color, &mut n.color2, &mut n.second_color] {
                    if !c.is_empty() {
                        *c = color(c)?;
                    }
                }
                for c in [&mut n.shadow_color, &mut n.glow_color, &mut n.accent_color] {
                    *c = color(c)?;
                }
                if !n.anim.is_empty() && !crate::letters::ANIMS.iter().any(|a| a.0 == n.anim) {
                    bail!("animasi teks '{}' tidak dikenal", n.anim);
                }
                n.stroke = n.stroke.clamp(0.0, 30.0);
                (n.shadow, n.shadow_blur) = (n.shadow.clamp(0.0, 40.0), n.shadow_blur.clamp(0.0, 100.0));
                (n.glow, n.round) = (n.glow.clamp(0.0, 100.0), n.round.clamp(0.0, 100.0));
                (n.spacing, n.line, n.curve) = (n.spacing.clamp(-10.0, 100.0), n.line.clamp(0.5, 3.0), n.curve.clamp(-100.0, 100.0));
                n.second = n.second.chars().take(300).collect();
                t.style = n;
            }
        }
        if let Some((at, d)) = ripple {
            if d > 0.0 {
                self.ripple_in(at, d);
            } else if d < 0.0 {
                self.ripple_out(at + d, at);
            }
            self.repack();
        }
        Ok(())
    }
}

impl Overlay {
    pub fn pose(&self) -> Pose {
        Pose { x: self.x, y: self.y, s: self.w, r: self.rotation, o: self.opacity }
    }
}

fn without(p: &Value, key: &str) -> Value {
    let mut p = p.clone();
    if let Some(m) = p.as_object_mut() {
        m.remove(key);
    }
    p
}

/// `null` mengembalikan warna asli; selain itu hanya kolom yang dikirim yang berubah.
fn new_grade(cur: &Grade, p: &Value) -> Result<Grade> {
    if p.is_null() {
        return Ok(Grade::default());
    }
    patch(cur, p)?.checked()
}

/// `null` menghapus topeng; selain itu hanya kolom yang dikirim yang berubah.
fn new_cut(cur: &Option<Cut>, p: &Value) -> Result<Option<Cut>> {
    if p.is_null() {
        return Ok(None);
    }
    patch(&cur.clone().unwrap_or_default(), p)?.checked().map(Some)
}

impl Doc {
    /// Ubah titik keyframe di waktu `t` pada timeline: `add`, `delete`, `clear`, atau `ease`.
    /// `move` memakai `to` (waktu timeline), `bend` memakai `bend` (lengkungan jalur sampai titik berikutnya).
    pub fn key_shape(&mut self, id: u32, t: f64, to: Option<f64>, bend: Option<[f64; 2]>) -> Result<()> {
        let (start, keys) = if let Some(v) = self.video.iter_mut().find(|v| v.id == id) {
            (v.start, &mut v.keys)
        } else {
            let o = self.overlay.iter_mut().find(|o| o.id == id && !o.adjust).context("keyframe hanya untuk klip video dan overlay")?;
            (o.start, &mut o.keys)
        };
        if let Some(to) = to {
            motion::slide(keys, snap(t - start), snap(to - start))?;
        }
        if let Some(b) = bend {
            motion::set_bend(keys, snap(t - start), b)?;
        }
        Ok(())
    }

    pub fn key(&mut self, id: u32, t: f64, action: &str, ease: &str) -> Result<()> {
        let (start, dur, pose, keys) = if let Some(v) = self.video.iter_mut().find(|v| v.id == id) {
            (v.start, v.dur, v.pose, &mut v.keys)
        } else {
            let o = self.overlay.iter_mut().find(|o| o.id == id && !o.adjust).context("keyframe hanya untuk klip video dan overlay")?;
            (o.start, o.dur, o.pose(), &mut o.keys)
        };
        let u = snap(t - start);
        match action {
            "add" => {
                if t < start - 1e-6 || t > start + dur + 1e-6 {
                    bail!("letakkan playhead di atas klip yang dipilih dulu");
                }
                let now = motion::at(keys, u).unwrap_or(pose);
                motion::put(keys, u, now);
            }
            "delete" => motion::remove(keys, u)?,
            "clear" => keys.clear(),
            "ease" => motion::set_ease(keys, u, ease)?,
            _ => bail!("perintah keyframe tidak dikenal"),
        }
        Ok(())
    }
}

/// Riwayat urungkan/ulangi untuk satu sesi editor.
#[derive(Default)]
pub struct Session {
    pub doc: Doc,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
}

impl Session {
    pub fn new(doc: Doc) -> Self {
        Session { doc, ..Default::default() }
    }

    pub fn edit<T>(&mut self, f: impl FnOnce(&mut Doc) -> Result<T>) -> Result<T> {
        let before = self.doc.clone();
        match f(&mut self.doc) {
            Ok(v) => {
                if self.doc != before {
                    self.undo.push(before);
                    self.redo.clear();
                    if self.undo.len() > 200 {
                        self.undo.remove(0);
                    }
                }
                Ok(v)
            }
            Err(e) => {
                self.doc = before;
                Err(e)
            }
        }
    }

    pub fn undo(&mut self) {
        if let Some(d) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, d));
        }
    }

    pub fn redo(&mut self) {
        if let Some(d) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, d));
        }
    }

    pub fn can(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub fn vid(dur: f64, inp: f64) -> VideoItem {
        VideoItem { inp, ..VideoItem::new("a.mp4".into(), dur, 100.0, Look::Framed, true) }
    }

    fn txt(start: f64, dur: f64) -> TextItem {
        TextItem { pop: true, ..TextItem::new("x", start, dur, 90.0, 0.7) }
    }

    fn doc() -> Doc {
        let mut d = Doc::default();
        d.push_video(vid(4.0, 10.0)); // 1
        d.push_video(vid(6.0, 30.0)); // 2
        d.push_text(txt(1.0, 1.0)); // 3
        d.push_text(txt(5.0, 1.0)); // 4
        d
    }

    #[test]
    fn split_then_delete_ripples() {
        let mut d = doc();
        let b = d.split(1, 2.5).unwrap();
        assert!((d.video[1].inp - 12.5).abs() < 1e-9 && (d.video[1].dur - 1.5).abs() < 1e-9);
        d.delete(b).unwrap();
        assert!((d.duration() - 8.5).abs() < 1e-9);
        assert!((d.text[1].start - 3.5).abs() < 1e-9);
        assert!((d.text[0].start - 1.0).abs() < 1e-9);
        assert!(d.split(1, 0.0).is_err());
    }

    #[test]
    fn trim_is_limited_by_source() {
        let mut d = doc();
        d.trim(1, true, 1.0).unwrap();
        assert!((d.video[0].inp - 11.0).abs() < 1e-9 && (d.video[0].dur - 3.0).abs() < 1e-9 && d.video[0].start == 0.0);
        assert!((d.video[1].start - 3.0).abs() < 1e-9);
        assert!((d.text[1].start - 4.0).abs() < 1e-9);
        d.trim(2, false, 9999.0).unwrap();
        assert!((d.video[1].dur - 70.0).abs() < 1e-9);
        d.trim(1, true, -50.0).unwrap();
        assert!(d.video[0].inp.abs() < 1e-9 && (d.video[0].dur - 14.0).abs() < 1e-9);
    }

    #[test]
    fn detach_cut_and_undo() {
        let mut s = Session::new(doc());
        let a = s.edit(|d| d.detach_audio(2)).unwrap();
        assert!(s.doc.video[1].muted && s.edit(|d| d.detach_audio(2)).is_err());
        s.edit(|d| d.split(a, 7.0)).unwrap();
        assert_eq!(s.doc.audio.len(), 2);
        s.undo();
        s.undo();
        assert!(s.doc.audio.is_empty() && !s.doc.video[1].muted && s.can() == (false, true));
        s.redo();
        assert_eq!(s.doc.audio.len(), 1);
    }

    #[test]
    fn reorder_and_insert_keep_track_packed() {
        let mut d = doc();
        d.move_to(2, 0.0).unwrap();
        assert_eq!(d.video.iter().map(|v| v.id).collect::<Vec<_>>(), [2, 1]);
        let id = d.insert_video(vid(2.0, 0.0), 6.0);
        assert_eq!(d.video[1].id, id);
        assert!(d.video.windows(2).all(|w| (w[0].start + w[0].dur - w[1].start).abs() < 1e-9));
        assert!(d.set(3, &json!({"color":"merah"})).is_err());
    }

    #[test]
    fn speed_and_reverse_keep_source_mapping() {
        let mut d = doc();
        d.set(1, &json!({"fx":{"speed":2.0}})).unwrap();
        assert!((d.video[0].dur - 2.0).abs() < 1e-9 && (d.video[1].start - 2.0).abs() < 1e-9 && (d.text[1].start - 3.0).abs() < 1e-9);
        let r = d.split(1, 1.0).unwrap();
        assert!((d.video[1].inp - 12.0).abs() < 1e-9 && r == d.video[1].id);
        // Klip mundur: bagian kiri memutar akhir sumber.
        let mut d = doc();
        d.set(1, &json!({"fx":{"reverse":true}})).unwrap();
        d.split(1, 1.0).unwrap();
        assert!((d.video[0].inp - 13.0).abs() < 1e-9 && (d.video[1].inp - 10.0).abs() < 1e-9);
        assert!(d.set(1, &json!({"fx":{"speed":"cepat"}})).is_err());
    }

    #[test]
    fn silence_cut_and_duplicate() {
        let mut d = doc();
        d.cut_range(1.0, 5.0).unwrap();
        assert!((d.duration() - 6.0).abs() < 1e-9, "{}", d.duration());
        let n = d.duplicate(1).unwrap();
        assert_eq!(d.video[1].id, n);
        assert!((d.duration() - 7.0).abs() < 1e-9);
    }

    #[test]
    fn overlay_props_are_limited() {
        let mut d = doc();
        d.overlay.push(Overlay { id: 50, src: "a.png".into(), ..Default::default() });
        d.set(50, &json!({"src":"/etc/passwd","x":9,"to":[0.5,0.5,0.2]})).unwrap();
        assert_eq!((d.overlay[0].src.as_str(), d.overlay[0].x), ("a.png", 1.5));
        assert!(d.needs_ffmpeg());
    }
}
