//! Operasi timeline yang menyentuh lebih dari satu klip: grup, tautan suara, slip, slide, roll, potong J dan L, salin tempel.

use crate::editor::{AudioItem, Doc, Kind, Overlay, TextItem, TextStyle, VideoItem, snap};
use crate::fx::Fx;
use crate::motion;
use anyhow::{Context, Result, bail};
use std::collections::HashMap;

const MIN_LEN: f64 = 0.1;
/// Dua tepi yang jaraknya di bawah ini dianggap berimpit.
const NEAR: f64 = 0.02;

/// Isi papan klip. Waktunya dihitung dari klip paling awal yang disalin.
#[derive(Debug, Clone, Default)]
pub struct Clipboard {
    video: Vec<VideoItem>,
    overlay: Vec<Overlay>,
    audio: Vec<AudioItem>,
    text: Vec<TextItem>,
    /// Klip pertama yang dipilih menjadi contoh untuk tempel atribut.
    lead: u32,
}

impl Clipboard {
    pub fn len(&self) -> usize {
        self.video.len() + self.overlay.len() + self.audio.len() + self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Sisa sumber di luar tepi kiri dan kanan, dalam detik timeline.
fn room(v: &VideoItem) -> (f64, f64) {
    if v.src.is_empty() {
        return (f64::INFINITY, f64::INFINITY);
    }
    let r = v.fx.speed;
    let (before, after) = (v.inp / r, ((v.src_dur - v.inp - v.span()) / r).max(0.0));
    if v.fx.reverse { (after, before) } else { (before, after) }
}

/// Geser tepi kanan sejauh `d` tanpa mengubah awal klip.
fn grow_right(v: &mut VideoItem, d: f64) {
    if v.fx.reverse && !v.src.is_empty() {
        v.inp = (v.inp - d * v.fx.speed).max(0.0);
    }
    v.dur = snap(v.dur + d);
}

/// Tambah isi sepanjang `d` di sebelah kiri.
fn grow_left(v: &mut VideoItem, d: f64) {
    if !v.fx.reverse && !v.src.is_empty() {
        v.inp = (v.inp - d * v.fx.speed).max(0.0);
    }
    motion::shift(&mut v.keys, d);
    v.fx.sound.shift(d);
    v.dur = snap(v.dur + d);
}

fn frames(d: f64) -> f64 {
    (d * 30.0).round() / 30.0
}

impl Doc {
    pub fn kind(&self, id: u32) -> Option<Kind> {
        if self.video.iter().any(|x| x.id == id) {
            Some(Kind::Video)
        } else if self.overlay.iter().any(|x| x.id == id) {
            Some(Kind::Overlay)
        } else if self.audio.iter().any(|x| x.id == id) {
            Some(Kind::Audio)
        } else {
            self.text.iter().any(|x| x.id == id).then_some(Kind::Text)
        }
    }

    /// (id, grup, awal, panjang) semua klip.
    fn all(&self) -> Vec<(u32, u32, f64, f64)> {
        let v = self.video.iter().map(|x| (x.id, x.group, x.start, x.dur));
        let o = self.overlay.iter().map(|x| (x.id, x.group, x.start, x.dur));
        let a = self.audio.iter().map(|x| (x.id, x.group, x.start, x.dur));
        v.chain(o).chain(a).chain(self.text.iter().map(|x| (x.id, x.group, x.start, x.dur))).collect()
    }

    fn span_of(&self, id: u32) -> Result<(f64, f64)> {
        self.all().into_iter().find(|x| x.0 == id).map(|x| (x.2, x.3)).context("klip tidak ditemukan")
    }

    fn group_mut(&mut self, id: u32) -> Option<&mut u32> {
        let v = self.video.iter_mut().map(|x| (x.id, &mut x.group));
        let o = self.overlay.iter_mut().map(|x| (x.id, &mut x.group));
        let a = self.audio.iter_mut().map(|x| (x.id, &mut x.group));
        v.chain(o).chain(a).chain(self.text.iter_mut().map(|x| (x.id, &mut x.group))).find(|x| x.0 == id).map(|x| x.1)
    }

    /// Tolak perubahan pada trek yang dikunci.
    pub fn guard(&self, id: u32) -> Result<()> {
        self.unlocked(self.kind(id).context("klip tidak ditemukan")?)
    }

    pub fn unlocked(&self, k: Kind) -> Result<()> {
        if self.tracks.get(k).lock {
            bail!("track {} sedang di-lock, unlock dulu", k.name());
        }
        Ok(())
    }

    /// Klip yang ikut berubah bersama `id`, termasuk dirinya. Anggota di trek terkunci dibiarkan.
    pub fn members(&self, id: u32) -> Vec<u32> {
        let all = self.all();
        let g = all.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(0);
        all.iter().filter(|x| x.0 == id || (g != 0 && x.1 == g && self.guard(x.0).is_ok())).map(|x| x.0).collect()
    }

    /// Lengkapi pilihan dengan anggota grupnya, tanpa kembar.
    pub fn expand(&self, ids: &[u32]) -> Vec<u32> {
        let mut out = vec![];
        for m in ids.iter().flat_map(|i| self.members(*i)) {
            if !out.contains(&m) {
                out.push(m);
            }
        }
        out
    }

    /// Dokumen seperti yang terdengar dan terlihat: trek tersembunyi dan bisu sudah dibuang.
    /// Video tersembunyi tetap ada karena menentukan panjang dan suaranya; gambarnya dihitamkan saat render.
    pub fn effective(&self) -> Doc {
        let mut d = self.clone();
        let t = self.tracks;
        if t.text.hide {
            d.text.clear();
        }
        if t.overlay.hide {
            d.overlay.clear();
        }
        if t.silent(Kind::Video) {
            d.video.iter_mut().for_each(|v| v.muted = true);
        }
        if t.silent(Kind::Overlay) {
            d.overlay.iter_mut().for_each(|o| o.muted = true);
        }
        if t.silent(Kind::Audio) {
            d.audio.clear();
        }
        d
    }

    pub fn split(&mut self, id: u32, t: f64) -> Result<u32> {
        self.guard(id)?;
        let members = self.members(id);
        let nid = self.split_one(id, t)?;
        if members.len() < 2 {
            return Ok(nid);
        }
        // Bagian kanan menjadi grup sendiri supaya kedua sisi bisa dipindah terpisah.
        let mut right = vec![nid];
        for m in members.into_iter().filter(|m| *m != id) {
            let (s, _) = self.span_of(m)?;
            if s >= t - NEAR {
                right.push(m);
            } else if let Ok(n) = self.split_one(m, t) {
                right.push(n);
            }
        }
        let g = if right.len() > 1 { self.id() } else { 0 };
        for r in right {
            if let Some(x) = self.group_mut(r) {
                *x = g;
            }
        }
        Ok(nid)
    }

    pub fn delete(&mut self, id: u32) -> Result<()> {
        let ripple = self.kind(id) == Some(Kind::Video);
        self.remove(&[id], ripple)
    }

    /// Hapus klip beserta grupnya. `ripple` menutup celah; tanpa itu bekas video menjadi layar hitam.
    pub fn remove(&mut self, ids: &[u32], ripple: bool) -> Result<()> {
        for i in ids {
            self.guard(*i)?;
        }
        let mut list = self.expand(ids);
        // Video terakhir: penghapusannya merapatkan trek lain, jadi anggota grup lain harus sudah tidak ada.
        list.sort_by_key(|i| self.kind(*i) == Some(Kind::Video));
        // Bila ada video, video itulah yang merapatkan semua trek; jangan dirapatkan dua kali.
        let has_video = list.iter().any(|i| self.kind(*i) == Some(Kind::Video));
        for id in list {
            let Some(k) = self.kind(id) else { continue };
            let (s, d) = self.span_of(id)?;
            if k == Kind::Video && !ripple {
                let last = self.video.last().is_some_and(|v| v.id == id);
                if last {
                    self.video.pop();
                } else if let Some(v) = self.video.iter_mut().find(|v| v.id == id) {
                    *v = VideoItem { id, start: s, ..VideoItem::new(String::new(), d, d, v.look, false) };
                }
                continue;
            }
            self.delete_one(id)?;
            if ripple && !has_video {
                let shift = |x: &mut f64| if *x >= s + d - NEAR { *x = snap(*x - d) };
                match k {
                    Kind::Audio => self.audio.iter_mut().for_each(|x| shift(&mut x.start)),
                    Kind::Overlay => self.overlay.iter_mut().for_each(|x| shift(&mut x.start)),
                    _ => self.text.iter_mut().for_each(|x| shift(&mut x.start)),
                }
            }
        }
        Ok(())
    }

    /// Geser tepi klip ke waktu `t`. Anggota grup yang tepinya berimpit ikut bergeser.
    pub fn trim(&mut self, id: u32, left: bool, t: f64) -> Result<()> {
        self.guard(id)?;
        let edge = |x: (f64, f64)| if left { x.0 } else { x.0 + x.1 };
        let at = edge(self.span_of(id)?);
        let mut near: Vec<u32> = self.members(id).into_iter().filter(|m| self.span_of(*m).is_ok_and(|x| (edge(x) - at).abs() < NEAR)).collect();
        // Video memimpin karena perubahannya menggeser trek lain.
        let lead = near.iter().copied().find(|m| self.kind(*m) == Some(Kind::Video)).unwrap_or(id);
        near.retain(|m| *m != lead);
        if self.kind(lead) != Some(Kind::Video) {
            for m in near.into_iter().chain([lead]) {
                self.trim_one(m, left, t)?;
            }
            return Ok(());
        }
        let (s, d) = self.span_of(lead)?;
        self.trim_one(lead, left, t)?;
        let grown = self.span_of(lead)?.1 - d;
        if grown > 0.0 {
            // Saat memendek, `ripple_out` sudah memotong anggota lain di tempat yang sama.
            for m in near {
                self.trim_one(m, left, if left { s } else { s + d + grown })?;
            }
        }
        Ok(())
    }

    /// Ubah beberapa klip sekaligus; yang jenisnya berbeda dari klip pertama dilewati.
    pub fn set_many(&mut self, ids: &[u32], p: &serde_json::Value) -> Result<()> {
        let k = self.kind(*ids.first().context("pilih klip dulu")?);
        for i in ids {
            if self.kind(*i) == k {
                self.guard(*i)?;
                self.set(*i, p)?;
            }
        }
        Ok(())
    }

    pub fn move_to(&mut self, id: u32, t: f64) -> Result<()> {
        self.move_many(&[id], id, t)
    }

    /// Pindahkan `lead` ke `t`; klip terpilih lain dan grupnya ikut bergeser sejauh itu.
    pub fn move_many(&mut self, ids: &[u32], lead: u32, t: f64) -> Result<()> {
        self.guard(lead)?;
        let mut list = self.expand(ids);
        let delta = t - self.span_of(lead)?.0;
        // Trek video selalu rapat, jadi hanya satu klip video yang berpindah urutan dan yang lain mengikuti grupnya.
        let video = list.iter().copied().find(|i| *i == lead && self.kind(*i) == Some(Kind::Video)).or_else(|| {
            self.members(lead).into_iter().find(|i| self.kind(*i) == Some(Kind::Video))
        });
        list.retain(|i| self.kind(*i) != Some(Kind::Video) && self.guard(*i).is_ok());
        let mut done: Vec<u32> = vec![];
        if let Some(v) = video {
            let old: HashMap<u32, f64> = self.video.iter().map(|x| (x.id, x.start)).collect();
            let at = old[&v] + delta;
            self.move_one(v, at)?;
            let moved: Vec<(u32, f64)> = self.video.iter().filter(|x| x.group != 0).map(|x| (x.group, x.start - old[&x.id])).collect();
            for (g, d) in moved {
                let l: Vec<u32> = self.all().iter().filter(|x| x.1 == g && !done.contains(&x.0) && self.kind(x.0) != Some(Kind::Video) && self.guard(x.0).is_ok()).map(|x| x.0).collect();
                for i in l {
                    let s = self.span_of(i)?.0;
                    self.move_one(i, s + d)?;
                    done.push(i);
                }
            }
        }
        list.retain(|i| !done.contains(i));
        if video.is_some() && list.iter().all(|i| *i != lead) && ids.len() < 2 {
            return Ok(());
        }
        // Seluruh pilihan berhenti bersama di detik 0, tidak ada yang tertinggal.
        let first = list.iter().filter_map(|i| self.span_of(*i).ok()).map(|x| x.0).fold(f64::INFINITY, f64::min);
        let delta = delta.max(-first);
        for i in list {
            let s = self.span_of(i)?.0;
            self.move_one(i, s + delta)?;
        }
        Ok(())
    }

    pub fn set_group(&mut self, ids: &[u32], on: bool) -> Result<()> {
        let list = self.expand(ids);
        if on && list.len() < 2 {
            bail!("pilih minimal dua klip untuk digabung jadi grup");
        }
        for i in &list {
            self.guard(*i)?;
        }
        let g = if on { self.id() } else { 0 };
        for i in list {
            if let Some(x) = self.group_mut(i) {
                *x = g;
            }
        }
        Ok(())
    }

    /// Ganti isi klip tanpa mengubah letak dan panjangnya: `d` detik lebih akhir di sumber.
    pub fn slip(&mut self, id: u32, d: f64) -> Result<()> {
        self.guard(id)?;
        let mut hit = false;
        for m in self.members(id) {
            if let Some(v) = self.video.iter_mut().find(|v| v.id == m && !v.src.is_empty()) {
                let d = if v.fx.reverse { -d } else { d } * v.fx.speed;
                v.inp = (v.inp + d).clamp(0.0, (v.src_dur - v.span()).max(0.0));
                hit = true;
            } else if let Some(a) = self.audio.iter_mut().find(|a| a.id == m) {
                a.inp = (a.inp + d).clamp(0.0, (a.src_dur - a.dur).max(0.0));
                hit = true;
            } else if let Some(o) = self.overlay.iter_mut().find(|o| o.id == m && o.video) {
                o.inp = (o.inp + d).clamp(0.0, (o.src_dur - o.dur).max(0.0));
                hit = true;
            }
        }
        if !hit {
            bail!("slip hanya untuk video dan suara");
        }
        Ok(())
    }

    /// Geser klip di antara dua tetangganya; tetangga memanjang dan memendek mengikuti.
    pub fn slide(&mut self, id: u32, d: f64) -> Result<()> {
        self.guard(id)?;
        let i = self.video.iter().position(|v| v.id == id).context("slide hanya untuk klip video")?;
        if i == 0 || i + 1 == self.video.len() {
            bail!("slide butuh klip di kiri dan kanannya");
        }
        let (p, n) = (&self.video[i - 1], &self.video[i + 1]);
        let lo = -(p.dur - MIN_LEN).min(room(n).0);
        let hi = (n.dur - MIN_LEN).min(room(p).1);
        let d = frames(d.clamp(lo.min(0.0), hi.max(0.0)));
        grow_right(&mut self.video[i - 1], d);
        grow_left(&mut self.video[i + 1], -d);
        self.repack();
        let others: Vec<u32> = self.members(id).into_iter().filter(|m| self.kind(*m) != Some(Kind::Video)).collect();
        for m in others {
            let s = self.span_of(m)?.0;
            self.move_one(m, s + d)?;
        }
        Ok(())
    }

    /// Pindahkan sambungan antara klip ini dan klip berikutnya tanpa mengubah panjang video.
    pub fn roll(&mut self, id: u32, d: f64) -> Result<()> {
        self.guard(id)?;
        let i = self.video.iter().position(|v| v.id == id).context("roll hanya untuk klip video")?;
        if i + 1 == self.video.len() {
            bail!("tidak ada klip setelahnya");
        }
        let (a, b) = (&self.video[i], &self.video[i + 1]);
        let (cut, bid) = (b.start, b.id);
        let lo = -(a.dur - MIN_LEN).min(room(b).0);
        let hi = (b.dur - MIN_LEN).min(room(a).1);
        let d = frames(d.clamp(lo.min(0.0), hi.max(0.0)));
        // Suara yang tertaut di sambungan ini ikut bergulir.
        let edge = |doc: &Doc, of: u32, left: bool| -> Vec<u32> {
            doc.members(of).into_iter().filter(|m| doc.kind(*m) != Some(Kind::Video) && doc.span_of(*m).is_ok_and(|(s, l)| (if left { s } else { s + l } - cut).abs() < NEAR)).collect()
        };
        let (ends, starts) = (edge(self, id, false), edge(self, bid, true));
        grow_right(&mut self.video[i], d);
        grow_left(&mut self.video[i + 1], -d);
        self.repack();
        for m in ends {
            self.trim_one(m, false, cut + d)?;
        }
        for m in starts {
            self.trim_one(m, true, cut + d)?;
        }
        Ok(())
    }

    /// Suara klip video sebagai item terpisah yang tertaut; dibuat bila belum ada.
    fn linked_audio(&mut self, id: u32) -> Result<u32> {
        let v = self.video.iter().find(|v| v.id == id).context("pilih klip video")?;
        let (src, muted) = (v.src.clone(), v.muted);
        if muted && let Some(a) = self.audio.iter().find(|a| self.members(id).contains(&a.id) && a.src == src) {
            return Ok(a.id);
        }
        let a = self.detach_audio(id)?;
        self.set_group(&[id, a], true)?;
        Ok(a)
    }

    /// Potong J (`d` negatif: suara klip berikutnya masuk lebih awal) atau L (`d` positif: suara klip ini berlanjut).
    pub fn split_edit(&mut self, id: u32, d: f64) -> Result<()> {
        self.guard(id)?;
        if self.tracks.audio.lock {
            bail!("track Audio sedang di-lock, unlock dulu");
        }
        let i = self.video.iter().position(|v| v.id == id).context("pilih klip video")?;
        let next = self.video.get(i + 1).context("tidak ada klip setelahnya")?;
        let (cut, next) = (next.start, next.id);
        let a = self.linked_audio(id)?;
        let b = self.linked_audio(next)?;
        let t = snap(cut + d);
        self.trim_one(a, false, t)?;
        self.trim_one(b, true, t)?;
        let end = self.span_of(a).map(|x| x.0 + x.1)?;
        let start = self.span_of(b)?.0;
        if (end - start).abs() > NEAR {
            // Salah satu rekaman habis: sambungkan di titik terjauh yang bisa dicapai keduanya.
            let t = if d < 0.0 { end.max(start) } else { end.min(start) };
            self.trim_one(a, false, t)?;
            self.trim_one(b, true, t)?;
        }
        Ok(())
    }

    /// Satukan lagi potongan yang bersambung di timeline dan di sumbernya.
    pub fn join(&mut self, id: u32) -> Result<()> {
        self.guard(id)?;
        const WHY: &str = "hanya potongan yang bersambung dari rekaman yang sama yang bisa disatukan";
        let members = self.members(id);
        let mut gone = vec![];
        for m in &members {
            let r = self.join_one(*m);
            match r {
                Ok(g) => gone.push(g),
                Err(e) if *m == id => return Err(e.context(WHY)),
                Err(_) => {}
            }
        }
        // Anggota grup kanan yang tersisa pindah ke grup kiri.
        let g = self.all().iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(0);
        let old: Vec<u32> = gone.iter().filter(|g| **g != 0).copied().collect();
        for (i, og, _, _) in self.all() {
            if old.contains(&og) && let Some(x) = self.group_mut(i) {
                *x = g;
            }
        }
        Ok(())
    }

    /// Hasilnya nomor grup potongan yang dilebur.
    fn join_one(&mut self, id: u32) -> Result<u32> {
        let near = |a: f64, b: f64| (a - b).abs() < 0.05;
        match self.kind(id).context("klip tidak ditemukan")? {
            Kind::Video => {
                let i = self.video.iter().position(|v| v.id == id).unwrap_or(0);
                let b = self.video.get(i + 1).context("tidak ada klip setelahnya")?.clone();
                let a = &mut self.video[i];
                let plain = |f: &Fx| { let mut f = Fx { fade_in: 0.0, fade_out: 0.0, ..f.clone() }; f.sound.curve.clear(); f };
                let follows = if a.src.is_empty() { true } else if a.fx.reverse { near(b.inp + b.span(), a.inp) } else { near(a.inp + a.span(), b.inp) };
                if a.src != b.src || !follows || a.look != b.look || a.zoom != b.zoom || a.anims.looped != b.anims.looped || a.muted != b.muted || plain(&a.fx) != plain(&b.fx) {
                    bail!("sumber atau pengaturannya berbeda");
                }
                if a.fx.reverse {
                    a.inp = b.inp;
                }
                let mut keys = b.keys;
                motion::shift(&mut keys, a.dur);
                a.keys.extend(keys);
                a.keys.sort_by(|x, y| x.t.total_cmp(&y.t));
                a.keys.dedup_by(|x, y| (x.t - y.t).abs() < 0.01);
                a.fx.sound.append(&b.fx.sound, a.dur);
                a.fx.fade_out = b.fx.fade_out;
                a.transition = b.transition;
                (a.anims.exit, a.anims.exit_dur) = (b.anims.exit, b.anims.exit_dur);
                a.dur = snap(a.dur + b.dur);
                self.video.remove(i + 1);
                self.repack();
                Ok(b.group)
            }
            Kind::Audio => {
                let a = self.audio.iter().find(|x| x.id == id).cloned().context("klip tidak ditemukan")?;
                let j = self.audio.iter().position(|b| b.id != id && b.src == a.src && near(b.start, a.start + a.dur) && near(b.inp, a.inp + a.dur) && b.gain_db == a.gain_db).context("tidak ada sambungannya")?;
                let b = self.audio.remove(j);
                if let Some(x) = self.audio.iter_mut().find(|x| x.id == id) {
                    x.dur = snap(a.dur + b.dur);
                    x.fx.sound.append(&b.fx.sound, a.dur);
                    x.fx.fade_out = b.fx.fade_out;
                }
                Ok(b.group)
            }
            Kind::Overlay => {
                let a = self.overlay.iter().find(|x| x.id == id).cloned().context("klip tidak ditemukan")?;
                let j = self.overlay.iter().position(|b| b.id != id && b.src == a.src && near(b.start, a.start + a.dur) && (!a.video || near(b.inp, a.inp + a.dur))).context("tidak ada sambungannya")?;
                let mut b = self.overlay.remove(j);
                motion::shift(&mut b.keys, a.dur);
                if let Some(x) = self.overlay.iter_mut().find(|x| x.id == id) {
                    x.dur = snap(a.dur + b.dur);
                    x.keys.extend(b.keys);
                }
                Ok(b.group)
            }
            Kind::Text => {
                let a = self.text.iter().find(|x| x.id == id).cloned().context("klip tidak ditemukan")?;
                let j = self.text.iter().position(|b| b.id != id && near(b.start, a.start + a.dur) && b.style.caption == a.style.caption).context("tidak ada sambungannya")?;
                let b = self.text.remove(j);
                if let Some(x) = self.text.iter_mut().find(|x| x.id == id) {
                    // Belahan teks yang sama tidak digandakan.
                    if b.text != a.text {
                        x.text = format!("{} {}", a.text, b.text);
                    }
                    x.dur = snap(a.dur + b.dur);
                    x.style.times.clear();
                }
                Ok(b.group)
            }
        }
    }

    pub fn copy(&self, ids: &[u32]) -> Result<Clipboard> {
        let l = self.expand(ids);
        let from = l.iter().filter_map(|i| self.span_of(*i).ok()).map(|x| x.0).fold(f64::INFINITY, f64::min);
        let mut c = Clipboard { lead: ids.first().copied().unwrap_or(0), ..Default::default() };
        macro_rules! take {
            ($t:ident) => {
                c.$t = self.$t.iter().filter(|x| l.contains(&x.id)).cloned().map(|mut x| {
                    x.start -= from;
                    x
                }).collect();
            };
        }
        take!(video);
        take!(overlay);
        take!(audio);
        take!(text);
        if c.is_empty() {
            bail!("pilih klip dulu");
        }
        Ok(c)
    }

    /// Tempel di waktu `t`; video masuk di sambungan terdekat. Hasilnya ID klip baru.
    pub fn paste(&mut self, c: &Clipboard, t: f64) -> Result<Vec<u32>> {
        if c.is_empty() {
            bail!("belum ada klip yang disalin");
        }
        for (k, any) in [(Kind::Video, !c.video.is_empty()), (Kind::Overlay, !c.overlay.is_empty()), (Kind::Audio, !c.audio.is_empty()), (Kind::Text, !c.text.is_empty())] {
            if any {
                self.unlocked(k)?;
            }
        }
        let mut groups: HashMap<u32, u32> = HashMap::new();
        let mut out = vec![];
        let mut base = snap(t);
        let mut at = t;
        for (n, v) in c.video.iter().enumerate() {
            let id = self.insert_video(v.clone(), at);
            let s = self.span_of(id)?;
            if n == 0 {
                base = (s.0 - v.start).max(0.0);
            }
            // Klip berikutnya tepat setelah yang baru ditempel.
            at = s.0 + s.1;
            out.push(id);
        }
        macro_rules! put {
            ($t:ident) => {
                for x in &c.$t {
                    let mut x = x.clone();
                    x.id = self.id();
                    x.start = snap(base + x.start);
                    out.push(x.id);
                    self.$t.push(x);
                }
            };
        }
        put!(overlay);
        put!(audio);
        put!(text);
        for i in &out {
            let g = self.group_mut(*i).map(|g| *g).unwrap_or(0);
            if g != 0 {
                let n = match groups.get(&g) {
                    Some(n) => *n,
                    None => {
                        let n = self.id();
                        groups.insert(g, n);
                        n
                    }
                };
                if let Some(x) = self.group_mut(*i) {
                    *x = n;
                }
            }
        }
        Ok(out)
    }

    /// Pakai tampilan klip yang disalin; isi, waktu, dan kecepatan tetap milik masing-masing.
    /// Buang bagian video saat teks-teks ini tampil, beserta teksnya.
    pub fn cut_text(&mut self, ids: &[u32]) -> Result<f64> {
        self.unlocked(Kind::Text)?;
        self.unlocked(Kind::Video)?;
        let mut spans: Vec<(f64, f64)> = self.text.iter().filter(|t| ids.contains(&t.id)).map(|t| (t.start, t.start + t.dur)).collect();
        if spans.is_empty() {
            bail!("pilih dulu baris subtitle");
        }
        self.text.retain(|t| !ids.contains(&t.id));
        spans.sort_by(|a, b| b.0.total_cmp(&a.0));
        let before = self.duration();
        let mut floor = f64::MAX;
        for (a, b) in spans {
            // Baris yang bertumpuk tidak dipotong dua kali.
            let b = b.min(floor);
            floor = a;
            if b - a >= MIN_LEN {
                self.cut_range(a, b)?;
            }
        }
        Ok(before - self.duration())
    }

    /// Buang beberapa kata dari satu teks beserta videonya.
    pub fn cut_words(&mut self, id: u32, words: &[usize]) -> Result<f64> {
        self.unlocked(Kind::Text)?;
        self.unlocked(Kind::Video)?;
        let t = self.text.iter().find(|t| t.id == id).context("teks tidak ditemukan")?.clone();
        let list: Vec<&str> = t.text.split_whitespace().collect();
        let gone = |i: usize| words.contains(&i);
        if !(0..list.len()).any(gone) {
            bail!("pilih dulu katanya");
        }
        if (0..list.len()).all(gone) {
            return self.cut_text(&[id]);
        }
        let starts = t.word_starts();
        let end = |i: usize| starts.get(i + 1).copied().unwrap_or(t.dur);
        let mut spans: Vec<(f64, f64)> = vec![];
        for i in (0..list.len()).filter(|i| gone(*i)) {
            match spans.last_mut() {
                Some(l) if (l.1 - starts[i]).abs() < 1e-6 => l.1 = end(i),
                _ => spans.push((starts[i], end(i))),
            }
        }
        // Potongan di bawah satu langkah minimum dibiarkan; katanya saja yang hilang.
        spans.iter_mut().for_each(|s| *s = (snap(t.start + s.0) - t.start, snap(t.start + s.1) - t.start));
        spans.retain(|s| s.1 - s.0 >= MIN_LEN);
        let before = self.duration();
        for (a, b) in spans.iter().rev() {
            self.cut_range(t.start + a, t.start + b)?;
        }
        let shift = |x: f64| x - spans.iter().map(|s| (x.min(s.1) - s.0).max(0.0)).sum::<f64>();
        let mut n = t.clone();
        // Ganti baris yang ditulis pengguna tetap ada.
        let mut i = 0;
        n.text = t.text.lines().map(|l| l.split_whitespace().filter(|_| { i += 1; !gone(i - 1) }).collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
        n.style.times = if t.style.times.is_empty() { vec![] } else { (0..list.len()).filter(|i| !gone(*i)).map(|i| shift(starts[i])).collect() };
        n.style.accent = t.style.accent.iter().filter(|i| !gone(**i)).map(|i| i - (0..*i).filter(|j| gone(*j)).count()).collect();
        n.dur = snap(shift(t.dur)).max(MIN_LEN);
        match self.text.iter_mut().find(|x| x.id == id) {
            Some(x) => *x = n,
            None => { self.text.push(n); }
        }
        Ok(before - self.duration())
    }

    pub fn paste_attributes(&mut self, c: &Clipboard, ids: &[u32]) -> Result<usize> {
        for i in ids {
            self.guard(*i)?;
        }
        let mut n = 0;
        fn first<T: Clone>(l: &[T], id: impl Fn(&T) -> u32, lead: u32) -> Option<T> {
            l.iter().find(|x| id(x) == lead).or(l.first()).cloned()
        }
        let fit = |keys: &[motion::Key], dur: f64| keys.iter().filter(|k| k.t <= dur + 1e-6).cloned().collect::<Vec<_>>();
        if let Some(a) = first(&c.video, |x| x.id, c.lead) {
            for v in self.video.iter_mut().filter(|v| ids.contains(&v.id) && !v.src.is_empty()) {
                v.fx = Fx { speed: v.fx.speed, ramp: v.fx.ramp.clone(), reverse: v.fx.reverse, ..a.fx.clone() };
                (v.look, v.zoom, v.cam, v.push_in, v.gain_db, v.pose, v.cut) = (a.look, a.zoom, a.cam, a.push_in, a.gain_db, a.pose, a.cut.clone());
                v.keys = fit(&a.keys, v.dur);
                v.anims = a.anims.clone();
                n += 1;
            }
        }
        if let Some(a) = first(&c.overlay, |x| x.id, c.lead) {
            for o in self.overlay.iter_mut().filter(|o| ids.contains(&o.id) && o.adjust == a.adjust) {
                let keep = o.clone();
                *o = Overlay {
                    id: keep.id, src: keep.src, video: keep.video, shape: keep.shape, color: keep.color, start: keep.start, dur: keep.dur, inp: keep.inp, src_dur: keep.src_dur,
                    aspect: keep.aspect, has_audio: keep.has_audio, gif: keep.gif, muted: keep.muted, group: keep.group, keys: fit(&a.keys, keep.dur), ..a.clone()
                };
                n += 1;
            }
        }
        if let Some(a) = first(&c.audio, |x| x.id, c.lead) {
            for x in self.audio.iter_mut().filter(|x| ids.contains(&x.id)) {
                (x.gain_db, x.fx, x.duck) = (a.gain_db, a.fx.clone(), a.duck);
                n += 1;
            }
        }
        if let Some(a) = first(&c.text, |x| x.id, c.lead) {
            for x in self.text.iter_mut().filter(|x| ids.contains(&x.id)) {
                (x.size, x.color, x.y, x.opacity, x.outline, x.pop) = (a.size, a.color.clone(), a.y, a.opacity, a.outline, a.pop);
                x.style = TextStyle { times: x.style.times.clone(), caption: x.style.caption, timer: x.style.timer.clone(), accent: x.style.accent.clone(), second: x.style.second.clone(), ..a.style.clone() };
                n += 1;
            }
        }
        if n == 0 {
            bail!("salin dulu klip yang sejenis, lalu tempel atributnya");
        }
        Ok(n)
    }

    /// Tukar rekaman klip; letak, panjang, efek, dan posisinya dipertahankan.
    pub fn replace(&mut self, id: u32, new: &VideoItem) -> Result<()> {
        self.guard(id)?;
        if let Some(v) = self.video.iter_mut().find(|v| v.id == id) {
            // Rekaman pengganti yang lebih pendek diperlambat hanya bila perlu; kalau tidak, klip dipendekkan.
            (v.src, v.src_dur, v.has_audio, v.inp, v.cam) = (new.src.clone(), new.src_dur, new.has_audio, 0.0, None);
            if v.look == crate::editor::Look::Stacked {
                v.look = crate::editor::Look::Framed;
            }
            let (s, e, max) = (v.start, v.start + v.dur, new.src_dur / v.fx.speed);
            if v.dur > max + 1e-6 {
                v.dur = snap(max).max(MIN_LEN);
                let ne = s + v.dur;
                self.ripple_out(ne, e);
                self.repack();
            }
            return Ok(());
        }
        let o = self.overlay.iter_mut().find(|o| o.id == id && o.shape.is_empty() && !o.adjust).context("pilih klip video atau overlay yang mau diganti")?;
        (o.src, o.video, o.gif, o.src_dur, o.has_audio, o.inp) = (new.src.clone(), true, false, new.src_dur, new.has_audio, 0.0);
        o.dur = o.dur.min(new.src_dur);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Look;
    use serde_json::json;

    fn vid(dur: f64, inp: f64) -> VideoItem {
        VideoItem { inp, ..VideoItem::new("a.mp4".into(), dur, 100.0, Look::Framed, true) }
    }

    /// Tiga klip: 4, 6, dan 5 detik.
    fn doc() -> Doc {
        let mut d = Doc::default();
        d.push_video(vid(4.0, 10.0)); // 1
        d.push_video(vid(6.0, 30.0)); // 2
        d.push_video(vid(5.0, 60.0)); // 3
        d.push_text(TextItem::new("satu", 5.0, 1.0, 90.0, 0.5)); // 4
        d
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} bukan {b}");
    }

    #[test]
    fn slip_slide_roll_keep_total_length() {
        let mut d = doc();
        d.slip(2, 5.0).unwrap();
        close(d.video[1].inp, 35.0);
        d.slip(2, 500.0).unwrap();
        close(d.video[1].inp, 94.0);
        d.slide(2, 1.0).unwrap();
        close(d.video[0].dur, 5.0);
        close(d.video[1].start, 5.0);
        close(d.video[2].inp, 61.0);
        close(d.video_end(), 15.0);
        d.roll(1, -2.0).unwrap();
        close(d.video[0].dur, 3.0);
        close(d.video[1].inp, 92.0);
        close(d.video[1].dur, 8.0);
        close(d.video_end(), 15.0);
        // Sumber klip kedua habis di kanan, jadi roll berhenti di batasnya.
        d.roll(2, 3.0).unwrap();
        close(d.video[1].dur, 8.0);
        assert!(d.slide(1, 1.0).is_err() && d.roll(3, 1.0).is_err() && d.slip(4, 1.0).is_err());
    }

    #[test]
    fn j_and_l_cuts_move_only_the_sound() {
        let mut d = doc();
        d.split_edit(1, -1.0).unwrap();
        assert_eq!(d.audio.len(), 2);
        close(d.audio[0].dur, 3.0);
        close(d.audio[1].start, 3.0);
        close(d.audio[1].inp, 29.0);
        close(d.video[1].start, 4.0);
        assert!(d.video[0].muted && d.video[1].muted && d.audio[0].group == d.video[0].group && d.audio[0].group != d.audio[1].group);
        // Diulang ke arah lain: suara yang sudah ada dipakai lagi.
        d.split_edit(1, 0.5).unwrap();
        assert_eq!(d.audio.len(), 2);
        close(d.audio[0].dur, 4.5);
        close(d.audio[1].start, 4.5);
    }

    #[test]
    fn groups_split_trim_move_and_delete_together() {
        let mut d = doc();
        let a = d.detach_audio(2).unwrap();
        d.set_group(&[2, a], true).unwrap();
        d.trim(2, true, 5.0).unwrap();
        close(d.audio[0].start, 4.0);
        close(d.audio[0].inp, 31.0);
        d.trim(2, true, 3.0).unwrap();
        close(d.audio[0].start, 4.0);
        close(d.audio[0].inp, d.video[1].inp);
        close(d.audio[0].dur, d.video[1].dur);
        d.trim(a, false, 6.0).unwrap();
        close(d.audio[0].dur, d.video[1].dur);
        let right = d.split(2, 5.0).unwrap();
        assert_eq!(d.audio.len(), 2);
        let g = d.video.iter().find(|v| v.id == right).unwrap().group;
        assert!(g != 0 && g != d.video[1].group && d.audio[1].group == g);
        d.join(2).unwrap();
        assert_eq!((d.audio.len(), d.video.len()), (1, 3));
        d.move_to(2, 0.0).unwrap();
        close(d.video[0].start, 0.0);
        assert_eq!(d.video[0].id, 2);
        close(d.audio[0].start, 0.0);
        d.audio.push(AudioItem { id: 90, ..AudioItem::new("m.mp3".into(), 12.0, 2.0) });
        let len = d.video[0].dur;
        d.delete(2).unwrap();
        assert!(d.audio.len() == 1 && d.video.len() == 2);
        close(d.audio[0].start, 12.0 - len);
    }

    #[test]
    fn delete_can_leave_a_gap_or_close_it() {
        let mut d = doc();
        d.remove(&[2], false).unwrap();
        assert!(d.video[1].src.is_empty());
        close(d.video_end(), 15.0);
        close(d.text[0].start, 5.0);
        let mut d = doc();
        d.push_text(TextItem::new("dua", 8.0, 1.0, 90.0, 0.5));
        d.remove(&[4], true).unwrap();
        close(d.text[0].start, 7.0);
        d.remove(&[1, 3], true).unwrap();
        assert_eq!(d.video.iter().map(|v| v.id).collect::<Vec<_>>(), [2]);
        close(d.video_end(), 6.0);
    }

    #[test]
    fn copy_paste_keeps_layout_and_attributes() {
        let mut d = doc();
        d.set_group(&[2, 4], true).unwrap();
        let c = d.copy(&[2]).unwrap();
        assert_eq!(c.len(), 2);
        let n = d.paste(&c, 15.0).unwrap();
        let v = d.video.iter().find(|v| v.id == n[0]).unwrap().clone();
        close(v.start, 15.0);
        close(d.text[1].start, 16.0);
        assert!(v.group == d.text[1].group && v.group != d.video[1].group);
        d.set(1, &json!({"fx":{"speed":2.0,"saturation":0.5},"gain_db":3.0})).unwrap();
        let c = d.copy(&[1]).unwrap();
        d.paste_attributes(&c, &[2, 3]).unwrap();
        assert!(d.video[1].fx.saturation == 0.5 && d.video[1].fx.speed == 1.0 && d.video[2].gain_db == 3.0);
        assert!(d.paste_attributes(&c, &[4]).is_err());
        assert!(d.paste(&Clipboard::default(), 0.0).is_err());
    }

    #[test]
    fn locked_and_silent_tracks() {
        let mut d = doc();
        d.audio.push(AudioItem { id: 50, ..AudioItem::new("m.mp3".into(), 0.0, 15.0) });
        d.tracks.text.lock = true;
        assert!(d.delete(4).is_err() && d.move_to(4, 0.0).is_err());
        d.delete(1).unwrap();
        close(d.text[0].start, 5.0);
        d.tracks.audio.solo = true;
        let e = d.effective();
        assert!(e.video.iter().all(|v| v.muted) && e.audio.len() == 1);
        d.tracks.audio = Default::default();
        d.tracks.audio.mute = true;
        d.tracks.text.hide = true;
        let e = d.effective();
        assert!(e.audio.is_empty() && e.text.is_empty() && !e.video[0].muted);
    }

    #[test]
    fn moving_a_selection_stops_together() {
        let mut d = doc();
        let b = d.push_text(TextItem::new("dua", 7.0, 1.0, 90.0, 0.5));
        d.move_many(&[4, b], b, 1.0).unwrap();
        close(d.text[0].start, 0.0);
        close(d.text[1].start, 2.0);
    }

    #[test]
    fn replace_shortens_when_the_new_clip_is_short() {
        let mut d = doc();
        d.set(2, &json!({"fx":{"saturation":0.3}})).unwrap();
        d.replace(2, &VideoItem::new("b.mp4".into(), 3.0, 3.0, Look::Framed, false)).unwrap();
        assert!(d.video[1].src == "b.mp4" && d.video[1].fx.saturation == 0.3);
        close(d.video[1].dur, 3.0);
        close(d.video[2].start, 7.0);
    }

    fn spoken() -> Doc {
        let mut d = Doc::default();
        d.push_video(vid(10.0, 0.0));
        let mut a = TextItem::new("halo ehm semua teman", 2.0, 2.0, 80.0, 0.8);
        a.style = TextStyle { caption: true, times: vec![0.0, 0.5, 1.0, 1.5], accent: vec![3], ..Default::default() };
        d.push_text(a);
        d.push_text(TextItem { style: TextStyle { caption: true, ..Default::default() }, ..TextItem::new("baris dua", 5.0, 1.0, 80.0, 0.8) });
        d
    }

    #[test]
    fn cutting_a_word_cuts_the_video_with_it() {
        let mut d = spoken();
        let id = d.text[0].id;
        assert!((d.cut_words(id, &[1]).unwrap() - 0.5).abs() < 1e-6);
        let t = d.text.iter().find(|t| t.id == id).unwrap();
        assert_eq!((t.text.as_str(), t.style.accent.clone()), ("halo semua teman", vec![2]));
        assert!((t.start - 2.0).abs() < 1e-6 && (t.dur - 1.5).abs() < 1e-6, "{t:?}");
        assert!(t.style.times.iter().zip([0.0, 0.5, 1.0]).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", t.style.times);
        assert!((d.duration() - 9.5).abs() < 1e-6);
        // Baris berikutnya ikut maju, dan video di sambungannya melompati kata yang dibuang.
        assert!(d.text.iter().any(|t| t.text == "baris dua" && (t.start - 4.5).abs() < 1e-6));
        assert_eq!(d.video.len(), 2);
        assert!((d.video[1].start - 2.5).abs() < 1e-6 && (d.video[1].inp - 3.0).abs() < 1e-6);
        assert!(d.cut_words(id, &[9]).is_err());
    }

    #[test]
    fn cutting_whole_lines_removes_text_and_video() {
        let mut d = spoken();
        let ids: Vec<u32> = d.text.iter().map(|t| t.id).collect();
        assert!((d.cut_text(&ids).unwrap() - 3.0).abs() < 1e-6);
        assert!(d.text.is_empty() && (d.duration() - 7.0).abs() < 1e-6);
        let mut d = spoken();
        let id = d.text[0].id;
        d.cut_words(id, &[0, 1, 2, 3]).unwrap();
        assert!(d.text.len() == 1 && (d.duration() - 8.0).abs() < 1e-6);
        let mut d = spoken();
        d.tracks.video.lock = true;
        assert!(d.cut_words(id, &[1]).is_err() && (d.duration() - 10.0).abs() < 1e-6);
    }
}
