//! Perintah editor yang hanya mengubah timeline. Dipakai editor di layar, MCP, dan AI yang mengedit klip otomatis,
//! jadi ketiganya selalu bekerja dengan cara yang sama.

use crate::config::Settings;
use crate::editor::{self, Doc, Kind, Overlay, TextItem};
use crate::fx;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "editor.split", "editor.delete", "editor.trim", "editor.move", "editor.join", "editor.slip",
    "editor.slide", "editor.roll", "editor.split_edit", "editor.group", "editor.track", "editor.loudness",
    "editor.volume_key", "editor.detach", "editor.set", "editor.set_many", "editor.key", "editor.text",
    "editor.text_style", "editor.cut_text", "editor.cut_words", "editor.keywords", "editor.duplicate", "editor.all",
    "editor.shape", "editor.caption_style", "editor.adjust",
];

fn text<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("").trim()
}

pub fn template(s: &Settings, id: &str) -> Result<Value> {
    crate::letters::templates().into_iter().chain(s.text_styles.clone()).find(|x| x["id"] == id).context("template teks tidak ditemukan")
}

struct Edit<'a> {
    doc: &'a mut Doc,
    s: &'a Settings,
}

impl Edit<'_> {
    fn edit<T>(&mut self, f: impl FnOnce(&mut Doc) -> Result<T>) -> Result<()> {
        f(self.doc).map(|_| ())
    }

    fn text_template(&self, id: &str) -> Result<Value> {
        template(self.s, id)
    }

    fn run(&mut self, name: &str, a: &Value) -> Result<()> {
        let num = |k: &str| a[k].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0);
        // `ids` untuk banyak klip, `id` untuk satu.
        let ids = || -> Result<Vec<u32>> {
            let l: Vec<u32> = a["ids"].as_array().into_iter().flatten().chain(a["ids"].is_null().then_some(&a["id"])).filter_map(|x| x.as_u64()).map(|x| x as u32).collect();
            if l.is_empty() { bail!("pilih klip di timeline dulu") } else { Ok(l) }
        };
        let item = || a["id"].as_u64().map(|x| x as u32).context("pilih klip di timeline dulu");
        match name {
            "editor.split" => {
                let (i, t) = (item()?, num("t"));
                return self.edit(|d| d.split(i, t));
            }
            "editor.delete" => {
                let l = ids()?;
                let ripple = a["ripple"].as_bool();
                return self.edit(|d| {
                    // Bawaannya: video merapat, jenis lain dihapus di tempat.
                    let ripple = ripple.unwrap_or_else(|| l.iter().any(|i| d.kind(*i) == Some(Kind::Video)));
                    d.remove(&l, ripple)
                });
            }
            "editor.trim" => {
                let (i, t) = (item()?, num("t"));
                return self.edit(|d| d.trim(i, a["left"].as_bool().unwrap_or(false), t));
            }
            "editor.move" => {
                let (l, t) = (ids()?, num("t"));
                let lead = a["id"].as_u64().map_or(l[0], |x| x as u32);
                return self.edit(|d| d.move_many(&l, lead, t));
            }
            "editor.join" => {
                let i = item()?;
                return self.edit(|d| d.join(i));
            }
            "editor.slip" | "editor.slide" | "editor.roll" | "editor.split_edit" => {
                let (i, x) = (item()?, num("d"));
                return self.edit(|d| match name {
                    "editor.slip" => d.slip(i, x),
                    "editor.slide" => d.slide(i, x),
                    "editor.roll" => d.roll(i, x),
                    _ => d.split_edit(i, x),
                });
            }
            "editor.group" => {
                let (l, on) = (ids()?, a["on"].as_bool().unwrap_or(true));
                return self.edit(|d| d.set_group(&l, on));
            }
            "editor.track" => {
                let gain = a["gain_db"].as_f64();
                let on = a["on"].as_bool().or(gain.map(|_| true)).context("isi on dengan true atau false")?;
                let (t, k) = (text(a, "track").to_string(), text(a, "key").to_string());
                return self.edit(|d| {
                    let t = match t.as_str() {
                        "video" => &mut d.tracks.video,
                        "overlay" => &mut d.tracks.overlay,
                        "audio" => &mut d.tracks.audio,
                        "text" => &mut d.tracks.text,
                        _ => bail!("track harus video, overlay, audio, atau text"),
                    };
                    if let Some(g) = gain {
                        t.gain_db = g.clamp(-60.0, 20.0);
                        return Ok(());
                    }
                    match k.as_str() {
                        "lock" => t.lock = on,
                        "hide" => t.hide = on,
                        "mute" => t.mute = on,
                        "solo" => t.solo = on,
                        _ => bail!("key harus lock, hide, mute, atau solo"),
                    }
                    Ok(())
                });
            }
            "editor.loudness" => {
                let i = text(a, "id").to_string();
                if !crate::sound::LOUDS.iter().any(|l| l.0 == i) {
                    bail!("pilihan volume akhir tidak dikenal");
                }
                return self.edit(|d| {
                    d.loudness = i;
                    Ok(())
                });
            }
            "editor.volume_key" => {
                let (i, t) = (item()?, num("t"));
                return self.edit(|d| {
                    d.guard(i)?;
                    d.volume_key(i, t, text(a, "action"), a["db"].as_f64())
                });
            }
            "editor.detach" => {
                let i = item()?;
                return self.edit(|d| {
                    d.guard(i)?;
                    d.detach_audio(i)
                });
            }
            "editor.set" => {
                let i = item()?;
                return self.edit(|d| {
                    d.guard(i)?;
                    d.set(i, &a["props"])
                });
            }
            "editor.set_many" => {
                let l = ids()?;
                return self.edit(|d| d.set_many(&l, &a["props"]));
            }
            "editor.key" => {
                let (i, t) = (item()?, num("t"));
                return self.edit(|d| {
                    d.guard(i)?;
                    match text(a, "action") {
                        "move" => d.key_shape(i, t, Some(a["to"].as_f64().context("isi to dengan waktu tujuan")?), None),
                        "bend" => d.key_shape(i, t, None, Some(serde_json::from_value(a["bend"].clone()).context("isi bend dengan [x, y]")?)),
                        x => d.key(i, t, x, text(a, "ease")),
                    }
                });
            }
            "editor.text" => {
                let t = num("t");
                let look = match text(a, "template") { "" => None, i => Some(self.text_template(i)?) };
                return self.edit(|d| {
                    d.unlocked(Kind::Text)?;
                    let i = d.push_text(TextItem::new("Teks baru", t, 3.0, 92.0, 0.5));
                    if let Some(x) = &look {
                        let mut p = x["props"].clone();
                        p["text"] = x["text"].clone();
                        d.set(i, &p)?;
                    }
                    Ok(i)
                });
            }
            "editor.text_style" => {
                let look = self.text_template(text(a, "template"))?;
                let ids: Vec<u32> = serde_json::from_value(a["ids"].clone()).unwrap_or_default();
                return self.edit(|d| {
                    let ids = if ids.is_empty() { d.text.iter().filter(|t| t.style.caption).map(|t| t.id).collect() } else { ids };
                    if ids.is_empty() {
                        bail!("pilih dulu teksnya");
                    }
                    for i in ids {
                        d.guard(i)?;
                        let t = d.text.iter_mut().find(|t| t.id == i).context("pilih klip teks")?;
                        // Mulai dari gaya bawaan, supaya sisa gaya lama tidak bercampur.
                        let old = std::mem::take(&mut t.style);
                        t.style = editor::TextStyle { x: old.x, times: old.times, accent: old.accent, second: old.second, caption: old.caption, timer: old.timer, ..Default::default() };
                        let mut p = look["props"].clone();
                        if t.style.caption && let Some(m) = p.as_object_mut() {
                            m.remove("size");
                        }
                        if let Some(m) = p["style"].as_object_mut() {
                            m.remove("timer");
                        }
                        d.set(i, &p)?;
                    }
                    Ok(())
                });
            }
            "editor.cut_text" => {
                let ids: Vec<u32> = serde_json::from_value(a["ids"].clone()).context("ids")?;
                return self.edit(|d| d.cut_text(&ids));
            }
            "editor.cut_words" => {
                let (i, w): (u32, Vec<usize>) = (item()?, serde_json::from_value(a["words"].clone()).context("words")?);
                return self.edit(|d| d.cut_words(i, &w));
            }
            "editor.keywords" => {
                let on = a["on"].as_bool().unwrap_or(true);
                return self.edit(|d| {
                    d.unlocked(Kind::Text)?;
                    let mut n = 0;
                    for t in d.text.iter_mut().filter(|t| t.style.caption) {
                        t.style.accent = if on { crate::letters::keyword(&t.text).into_iter().collect() } else { vec![] };
                        n += 1;
                    }
                    if n == 0 {
                        bail!("belum ada subtitle");
                    }
                    Ok(())
                });
            }
            "editor.duplicate" => {
                let i = item()?;
                return self.edit(|d| {
                    d.guard(i)?;
                    d.duplicate(i)
                });
            }
            "editor.all" => {
                let i = item()?;
                return self.edit(|d| {
                    d.guard(i)?;
                    d.apply_to_all(i, a["transition"].as_bool().unwrap_or(false))
                });
            }
            "editor.shape" => {
                let (i, c) = (item()?, text(a, "color").to_string());
                let s = self.s;
                return self.edit(|d| {
                    d.set(i, &json!({"color":c}))?;
                    let o = d.overlay.iter_mut().find(|o| o.id == i && !o.shape.is_empty()).context("pilih bentuk dulu")?;
                    o.src = fx::shape_png(s, &o.shape, &o.color)?.0.to_string_lossy().into_owned();
                    Ok(())
                });
            }
            "editor.caption_style" => {
                return self.edit(|d| {
                    let ids: Vec<u32> = d.text.iter().filter(|t| t.style.caption).map(|t| t.id).collect();
                    if ids.is_empty() {
                        bail!("belum ada subtitle");
                    }
                    let mut p = a["props"].clone();
                    if let Some(m) = p.as_object_mut() {
                        m.remove("text");
                    }
                    ids.into_iter().try_for_each(|i| d.set(i, &p))
                });
            }
            "editor.adjust" => {
                let t = editor::snap(num("t"));
                return self.edit(|d| {
                    d.unlocked(Kind::Overlay)?;
                    let dur = a["dur"].as_f64().unwrap_or((d.duration() - t).clamp(1.0, 10.0)).clamp(0.2, 36000.0);
                    let id = d.id();
                    let aspect = d.w as f64 / d.h as f64;
                    d.overlay.push(Overlay { id, adjust: true, start: t, dur: editor::snap(dur), w: 1.0, aspect, ..Default::default() });
                    Ok(())
                });
            }
            _ => bail!("perintah tidak dikenal: {name}"),
        }
    }
}

pub fn run(doc: &mut Doc, s: &Settings, name: &str, a: &Value) -> Result<()> {
    Edit { doc, s }.run(name, a)
}
