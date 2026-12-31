//! Belajar selama jeda antar putaran: mengamati video publik di sekitar channel yang dipantau, lalu mencari
//! ciri yang lebih ramai. Algoritma YouTube tidak dibuka ke umum, jadi hasilnya pola yang teramati, bukan rumus.

use crate::config::Settings;
use crate::db::Db;
use crate::seo::{self, Research};
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Kueri bergantian supaya contohnya bertambah, bukan itu-itu saja.
/// Saringan YouTube: video di bawah 4 menit, yang pertama khusus bulan ini.
const ANGLES: &[(&str, &str)] = &[("", MONTH), ("", ANY), ("live", MONTH), ("live", ANY), ("clip", MONTH), ("clip", ANY)];
const MONTH: &str = "EgYIBBABGAE%3D";
const ANY: &str = "EgQQARgB";
/// Satu channel tidak diriset lagi sebelum selang ini.
const FRESH_H: i64 = 2;
const KEEP: usize = 400;
/// Pembuka yang didengarkan tiap riset. Sedikit saja supaya YouTube tidak menolak.
const HEAR: usize = 6;
/// Klip sendiri minimal per gaya sebelum hasilnya dipercaya.
const OWN: usize = 3;
/// Jumlah contoh minimal sebelum suatu ciri dianggap pola.
const ENOUGH: usize = 8;
/// Video yang hampir tidak ditonton tidak memberi tahu apa-apa.
const FLOOR: f64 = 1000.0;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Seen {
    pub id: String,
    pub title: String,
    pub views: f64,
    pub seconds: f64,
    /// Lima detik pertamanya; `None` = belum didengarkan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Opening>,
}

/// Pembuka video dari teks otomatis YouTube.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// Detik kata pertama; negatif = tidak ada teksnya.
    pub first: f64,
    pub text: String,
    pub words: usize,
}

/// Cara membuka klip. Dipilih AI per momen, dicatat, lalu dibandingkan dengan views klip sendiri.
pub const STYLES: &[(&str, &str, &str)] = &[
    ("langsung", "Langsung ke kejadian", "segmen pertama dimulai tepat di kalimat yang sudah tegang atau aneh, tanpa sapaan atau basa-basi"),
    ("cuplikan", "Cuplikan puncak di awal", "1,5 sampai 3 detik paling heboh dari bagian action diputar dulu, lalu cerita mundur ke awalnya"),
    ("pertanyaan", "Pertanyaan yang belum dijawab", "hook berupa pertanyaan yang jawabannya baru ada di resolution"),
    ("taruhan", "Taruhan atau ancaman", "hook menyebut apa yang bisa hilang atau gagal, dan segmen pertama langsung menunjukkannya"),
];

pub fn style_name(id: &str) -> &'static str {
    STYLES.iter().find(|s| s.0 == id).map_or("", |s| s.1)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Topic {
    pub name: String,
    pub at: Option<DateTime<Utc>>,
    pub turn: usize,
    pub videos: Vec<Seen>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Trait {
    pub kind: &'static str,
    pub label: &'static str,
    pub samples: usize,
    /// Berapa kali lebih sering muncul di video ramai.
    pub ratio: f64,
}

/// Bekal untuk memilih momen dan menulis judul.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hint {
    pub seconds: Option<f64>,
    pub words: Vec<String>,
    pub text: String,
    /// Bekal untuk tiga detik pertama.
    pub hook: String,
}

fn key(id: &str) -> String {
    format!("belajar:{id}")
}

fn topic(db: &Db, id: &str) -> Topic {
    db.get_state(&key(id)).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Channel yang paling lama tidak diriset.
pub fn due(db: &Db, s: &Settings, now: DateTime<Utc>) -> Option<(String, String)> {
    s.channels.iter().filter(|c| c.enabled).map(|c| (topic(db, &c.id).at, c))
        .filter(|(at, _)| at.is_none_or(|t| now - t >= Duration::hours(FRESH_H)))
        .min_by_key(|(at, _)| *at).map(|(_, c)| (c.id.clone(), c.name.clone()))
}

fn read(v: &Value) -> Vec<Seen> {
    v["entries"].as_array().into_iter().flatten().filter_map(|e| Some(Seen {
        id: e["id"].as_str()?.into(), title: e["title"].as_str().filter(|t| !t.is_empty())?.into(), views: e["view_count"].as_f64()?, seconds: e["duration"].as_f64()?, open: None,
    })).collect()
}

fn absorb(t: &mut Topic, new: Vec<Seen>) -> usize {
    let mut fresh = 0;
    for v in new {
        match t.videos.iter_mut().find(|x| x.id == v.id) {
            Some(x) => *x = Seen { open: x.open.take(), ..v },
            None => {
                t.videos.push(v);
                fresh += 1;
            }
        }
    }
    let extra = t.videos.len().saturating_sub(KEEP);
    t.videos.drain(..extra);
    fresh
}

fn short(t: &Topic) -> Vec<&Seen> {
    let mut l: Vec<&Seen> = t.videos.iter().filter(|v| v.seconds > 0.0 && v.seconds <= 180.5 && v.views >= FLOOR).collect();
    l.sort_by(|a, b| b.views.total_cmp(&a.views));
    l
}

/// Video yang pembukanya didengarkan berikutnya: separuh dari yang teramai, separuh dari sisanya, supaya bisa dibandingkan.
fn to_hear(t: &Topic) -> Vec<String> {
    let l = short(t);
    let (top, rest) = l.split_at(l.len() / 3);
    [top, rest].iter().flat_map(|p| p.iter().filter(|v| v.open.is_none()).take(HEAR / 2)).map(|v| v.id.clone()).collect()
}

/// Lima detik pertama dari teks otomatis berformat json3.
fn opening(v: &Value) -> Opening {
    let mut words: Vec<(f64, String)> = vec![];
    for e in v["events"].as_array().into_iter().flatten() {
        let at = e["tStartMs"].as_f64().unwrap_or(0.0);
        for g in e["segs"].as_array().into_iter().flatten() {
            let w = g["utf8"].as_str().unwrap_or("").trim();
            // [Musik] dan sejenisnya bukan ucapan.
            if !w.is_empty() && !w.starts_with('[') {
                words.push(((at + g["tOffsetMs"].as_f64().unwrap_or(0.0)) / 1000.0, w.into()));
            }
        }
    }
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    let first = words.first().map_or(-1.0, |w| w.0);
    let said: Vec<String> = words.into_iter().take_while(|w| w.0 < 5.0).map(|w| w.1).collect();
    Opening { first, words: said.len(), text: said.join(" ").chars().take(120).collect() }
}

/// Dengarkan pembuka beberapa video lewat teks otomatisnya; videonya tidak diunduh.
async fn hear(s: &Settings, t: &mut Topic) -> usize {
    let ids = to_hear(t);
    if ids.is_empty() {
        return 0;
    }
    let dir = s.work_dir.join("riset");
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::create_dir_all(&dir).is_err() {
        return 0;
    }
    let mut c = crate::proc::cmd(&s.ytdlp_path);
    c.args(["--no-warnings", "--ignore-errors", "--skip-download", "--write-auto-subs", "--sub-langs", ".*-orig", "--sub-format", "json3", "--sleep-requests", "1", "-o"])
        .arg(dir.join("%(id)s.%(ext)s")).arg("--").args(ids.iter().map(|i| format!("https://www.youtube.com/watch?v={i}")));
    // Sebagian video boleh gagal; yang berhasil tetap dipakai.
    let whole = crate::proc::run(c, std::time::Duration::from_secs(150), "riset pembuka").await.is_ok();
    let mut n = 0;
    let files: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    for id in ids {
        let found = files.iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{id}."))));
        let o = found.and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).map(|v| opening(&v));
        n += usize::from(o.is_some());
        if let Some(v) = t.videos.iter_mut().find(|v| v.id == id) {
            // Yang memang tidak punya teks ditandai supaya tidak dicoba terus.
            v.open = o.or_else(|| whole.then(|| Opening { first: -1.0, ..Default::default() }));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    n
}

/// Riset satu channel; mengembalikan kalimat hasilnya.
pub async fn study(db: &crate::publish::SharedDb, s: &Settings, id: &str, name: &str) -> Result<String> {
    let mut t = topic(&db.lock().unwrap(), id);
    let (word, filter) = ANGLES[t.turn % ANGLES.len()];
    let mut url = reqwest::Url::parse("https://www.youtube.com/results")?;
    url.query_pairs_mut().append_pair("search_query", format!("{name} {word}").trim());
    let found = seo::list(&s.ytdlp_path, &format!("{url}&sp={filter}"), 60).await?;
    let fresh = absorb(&mut t, read(&found));
    let heard = hear(s, &mut t).await;
    t.name = name.into();
    t.turn += 1;
    t.at = Some(Utc::now());
    db.lock().unwrap().set_state(&key(id), &serde_json::to_string(&t)?)?;
    let r = keywords(&t);
    let top = r.keywords.iter().take(3).map(|k| k.text.as_str()).collect::<Vec<_>>().join(", ");
    Ok(format!("{name}: {fresh} video baru dipelajari, total {}{}{}", t.videos.len(), if heard > 0 { format!(", {heard} pembuka didengarkan") } else { String::new() }, if top.is_empty() { String::new() } else { format!(". Yang sering muncul: {top}") }))
}

fn keywords(t: &Topic) -> Research {
    let e: Vec<Value> = t.videos.iter().map(|v| json!({"title":v.title,"view_count":v.views})).collect();
    let mut r = seo::analyze_results(&t.name, &json!({"entries":e}));
    // Nama channelnya sendiri pasti sering muncul dan tidak memberi tahu apa-apa.
    let own = t.name.to_lowercase();
    r.keywords.retain(|k| !k.text.split(' ').all(|w| own.contains(w) || ANGLES.iter().any(|a| a.0 == w)));
    r
}

/// Kata kunci yang sudah dipelajari untuk satu channel, bila masih baru.
pub fn research(db: &Db, id: &str) -> Option<Research> {
    let t = topic(db, id);
    t.at.filter(|a| Utc::now() - *a < Duration::days(7))?;
    Some(keywords(&t)).filter(|r| !r.keywords.is_empty())
}

const LENGTHS: &[(f64, f64, &str)] = &[(0.0, 20.0, "Di bawah 20 detik"), (20.0, 35.0, "20 sampai 35 detik"), (35.0, 50.0, "35 sampai 50 detik"), (50.0, 70.0, "50 sampai 70 detik"),
    (70.0, 100.0, "70 sampai 100 detik"), (100.0, 181.0, "100 detik sampai 3 menit")];

fn marks(v: &Seen) -> Vec<(&'static str, &'static str)> {
    let mut out = vec![];
    if let Some(l) = LENGTHS.iter().find(|l| v.seconds >= l.0 && v.seconds < l.1) {
        out.push(("panjang", l.2));
    }
    let t = &v.title;
    out.push(("judul", match t.chars().count() { 0..=30 => "Judul sampai 30 huruf", 31..=50 => "Judul 31 sampai 50 huruf", 51..=70 => "Judul 51 sampai 70 huruf", _ => "Judul lebih dari 70 huruf" }));
    if t.contains('?') {
        out.push(("judul", "Judul berupa pertanyaan"));
    }
    if t.chars().any(|c| c.is_ascii_digit()) {
        out.push(("judul", "Ada angka di judul"));
    }
    if t.contains('#') {
        out.push(("judul", "Ada hashtag di judul"));
    }
    if t.contains("...") || t.contains('…') {
        out.push(("judul", "Judul menggantung dengan titik-titik"));
    }
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    if letters > 5 && t.chars().filter(|c| c.is_uppercase()).count() * 10 > letters * 7 {
        out.push(("judul", "Judul huruf besar semua"));
    }
    if let Some(o) = v.open.as_ref().filter(|o| o.first >= 0.0) {
        out.extend(hooks(o).into_iter().map(|l| ("hook", l)));
    }
    out
}

fn hooks(o: &Opening) -> Vec<&'static str> {
    let low = o.text.to_lowercase();
    let has = |l: &[&str]| low.split(|c: char| !c.is_alphanumeric()).any(|w| l.contains(&w));
    let mut out = vec![if o.first < 1.0 { "Langsung bicara di detik pertama" } else if o.first < 3.0 { "Mulai bicara di detik 1 sampai 3" } else { "Lebih dari 3 detik pertama tanpa bicara" }];
    if low.contains('?') || has(&["apa", "kenapa", "gimana", "bagaimana", "siapa", "kok", "mana", "why", "what", "how", "who"]) {
        out.push("Dibuka dengan pertanyaan");
    }
    if low.contains('!') || has(&["anjir", "anjing", "anjay", "waduh", "aduh", "astaga", "hah", "woi", "woy", "wow", "gila", "buset", "omg", "wtf", "bro"]) {
        out.push("Dibuka dengan kaget atau teriakan");
    }
    if has(&["kalian", "kamu", "guys", "lu", "lo", "teman", "you", "chat"]) {
        out.push("Dibuka dengan bicara ke penonton");
    }
    if has(&["halo", "hai", "hello", "hi", "assalamualaikum", "welcome", "selamat"]) {
        out.push("Dibuka dengan sapaan");
    }
    if o.words >= 14 {
        out.push("Bicara cepat di 5 detik pertama");
    }
    out
}

/// Seberapa sering suatu ciri ada di sepertiga video teramai dibanding sisanya, dihitung per channel lalu digabung.
/// Memakai urutan, bukan jumlah penonton, supaya satu video viral atau akun kecil tidak mengacaukan angkanya.
pub fn traits(topics: &[Topic]) -> Vec<Trait> {
    let mut m: BTreeMap<(&str, &str), (f64, f64)> = BTreeMap::new();
    // Ciri hook hanya dibandingkan antar video yang pembukanya sudah didengarkan.
    let mut total: BTreeMap<bool, (f64, f64)> = BTreeMap::new();
    let mut seen = std::collections::HashSet::new();
    for t in topics {
        let mut short = short(t);
        short.retain(|v| seen.insert(v.id.as_str()));
        if short.len() < ENOUGH * 2 {
            continue;
        }
        let n = short.len() / 3;
        for (i, v) in short.iter().enumerate() {
            for heard in [false, true] {
                if !heard || v.open.as_ref().is_some_and(|o| o.first >= 0.0) {
                    let x = total.entry(heard).or_default();
                    if i < n { x.0 += 1.0 } else { x.1 += 1.0 }
                }
            }
            for k in marks(v) {
                let x = m.entry(k).or_default();
                if i < n { x.0 += 1.0 } else { x.1 += 1.0 }
            }
        }
    }
    let mut out: Vec<Trait> = m.into_iter().filter(|(_, (a, b))| a + b >= ENOUGH as f64)
        .map(|((kind, label), (a, b))| {
            let (top, rest) = total[&(kind == "hook")];
            Trait { kind, label, samples: (a + b) as usize, ratio: (((a + 0.5) / (top + 1.0)) / ((b + 0.5) / (rest + 1.0))).clamp(0.2, 5.0) }
        }).collect();
    out.sort_by(|a, b| b.ratio.total_cmp(&a.ratio));
    out
}

fn topics(db: &Db, s: &Settings) -> Vec<Topic> {
    s.channels.iter().map(|c| topic(db, &c.id)).filter(|t| !t.videos.is_empty()).collect()
}

pub fn hint(db: &Db, s: &Settings, channel: &str) -> Hint {
    if !s.seo_research_enabled {
        return Hint::default();
    }
    let tr = traits(&topics(db, s));
    let good: Vec<&Trait> = tr.iter().filter(|t| t.ratio >= 1.3).collect();
    // Panjang pilihan pengguna hanya digeser sedikit, tidak diganti.
    let seconds = good.iter().find(|t| t.kind == "panjang").and_then(|t| LENGTHS.iter().find(|l| l.2 == t.label))
        .map(|l| s.target_content_seconds + ((l.0 + l.1) / 2.0 - s.target_content_seconds).clamp(-15.0, 15.0))
        .map(|x| x.clamp(s.min_content_seconds, s.max_content_seconds)).filter(|x| (x - s.target_content_seconds).abs() >= 1.0);
    let r = research(db, channel).unwrap_or_default();
    let words: Vec<String> = r.keywords.iter().map(|k| k.text.clone()).take(12).collect();
    let mut text = String::new();
    if !words.is_empty() {
        text += &format!("Topik yang sering muncul di video ramai channel ini: {}. ", words.join(", "));
    }
    if !good.is_empty() {
        text += &format!("Ciri video pendek yang lebih ramai: {}.", good.iter().take(4).map(|t| t.label.to_lowercase()).collect::<Vec<_>>().join(", "));
    }
    let hook = hook_hint(db, s, channel, &tr);
    Hint { seconds, words, text, hook }
}

/// Hasil gaya pembuka pada klip sendiri: (gaya, jumlah klip, views tengah dibanding semua klip).
pub fn own_styles(db: &Db) -> Vec<(&'static str, usize, Option<f64>)> {
    let rows = db.metric_rows().unwrap_or_default();
    // Satu klip dihitung sekali per platform, dari pengambilan terakhir yang umurnya minimal sehari.
    let mut last: BTreeMap<&str, (&crate::analytics::MetricRow, f64)> = BTreeMap::new();
    for r in &rows {
        if let (Some(v), Some(_)) = (r.sample.views, crate::analytics::age_bucket(r.published_at, r.sample.captured_at)) {
            let e = last.entry(&r.publication_id).or_insert((r, v as f64));
            if r.sample.captured_at > e.0.sample.captured_at {
                *e = (r, v as f64);
            }
        }
    }
    let mid = |mut l: Vec<f64>| { l.sort_by(f64::total_cmp); l.get(l.len() / 2).copied() };
    // Dibandingkan dalam channel yang sama, supaya channel besar tidak membuat satu gaya terlihat hebat.
    let mut base: BTreeMap<(&str, &str), Vec<f64>> = BTreeMap::new();
    for (r, v) in last.values() {
        base.entry((&r.platform, &r.channel_id)).or_default().push(*v);
    }
    let base: BTreeMap<_, _> = base.into_iter().filter_map(|(k, l)| Some((k, mid(l)?))).collect();
    STYLES.iter().map(|(id, _, _)| {
        let l: Vec<f64> = last.values().filter(|(r, _)| r.opening == *id).filter_map(|(r, v)| base.get(&(r.platform.as_str(), r.channel_id.as_str())).filter(|b| **b > 0.0).map(|b| v / b)).collect();
        (*id, l.len(), if l.len() >= OWN { mid(l) } else { None })
    }).collect()
}

/// Tambahkan kata kunci yang dicari orang untuk topik live yang sedang dikerjakan.
pub fn with_topic(h: &mut Hint, r: Option<&Research>) {
    let Some(r) = r.filter(|r| !r.keywords.is_empty()) else { return };
    let l = |v: Vec<&str>| v.join(", ");
    h.text = format!("Kata kunci di video ramai untuk topik live ini: {}. {}{}", l(r.keywords.iter().take(12).map(|k| k.text.as_str()).collect()),
        if r.hashtags.is_empty() { String::new() } else { format!("Hashtag yang dipakai: {}. ", l(r.hashtags.iter().take(8).map(String::as_str).collect())) }, h.text);
}

/// Ringkasan riset untuk saran.md, satu baris per hal.
pub fn advice(db: &Db, s: &Settings) -> Vec<String> {
    if !s.seo_research_enabled {
        return vec![];
    }
    let list = topics(db, s);
    let mut out: Vec<String> = s.channels.iter().filter_map(|c| {
        let r = research(db, &c.id)?;
        let tags = r.hashtags.iter().take(6).cloned().collect::<Vec<_>>().join(" ");
        Some(format!("{}: kata kunci {}{}", c.name, r.keywords.iter().take(8).map(|k| k.text.as_str()).collect::<Vec<_>>().join(", "), if tags.is_empty() { String::new() } else { format!("; hashtag {tags}") }))
    }).collect();
    let tr = traits(&list);
    for (hook, name) in [(false, "Ciri video pendek"), (true, "Tiga detik pertama")] {
        let pick = |f: &dyn Fn(f64) -> bool| tr.iter().filter(|t| (t.kind == "hook") == hook && f(t.ratio)).take(4).map(|t| format!("{} ({:.1}x)", t.label.to_lowercase(), t.ratio)).collect::<Vec<_>>().join(", ");
        for (l, which) in [(pick(&|r| r >= 1.2), "lebih sering ada di video ramai"), (pick(&|r| r <= 0.8), "lebih sering ada di video sepi")] {
            if !l.is_empty() {
                out.push(format!("{name} yang {which}: {l}"));
            }
        }
    }
    let own: Vec<String> = own_styles(db).iter().filter_map(|(id, n, r)| r.map(|r| format!("{} {r:.1}x dari {n} klip", style_name(id).to_lowercase()))).collect();
    if !own.is_empty() {
        out.push(format!("Gaya pembuka di klip sendiri dibanding biasanya: {}", own.join(", ")));
    }
    out
}

fn hook_hint(db: &Db, s: &Settings, channel: &str, tr: &[Trait]) -> String {
    let mut out = String::new();
    let pick = |f: &dyn Fn(f64) -> bool| tr.iter().filter(|t| t.kind == "hook" && f(t.ratio)).take(3).map(|t| t.label.to_lowercase()).collect::<Vec<_>>().join(", ");
    let (good, bad) = (pick(&|r| r >= 1.2), pick(&|r| r <= 0.8));
    if !good.is_empty() {
        out += &format!("Pembuka yang lebih sering ada di video ramai: {good}. ");
    }
    if !bad.is_empty() {
        out += &format!("Yang lebih sering ada di video sepi: {bad}. ");
    }
    let own = own_styles(db);
    let known: Vec<String> = own.iter().filter_map(|(id, n, r)| r.map(|r| format!("{id} {r:.1}x dari {n} klip"))).collect();
    if !known.is_empty() {
        out += &format!("Hasil gaya pembuka di klip pengguna sendiri dibanding biasanya: {}. Ini lebih penting daripada pola video orang lain. ", known.join(", "));
    }
    // Gaya yang jarang dicoba diberi giliran, supaya perbandingannya terus bertambah.
    let used: Vec<String> = db.recent_openings(12).unwrap_or_default();
    if let Some((id, ..)) = STYLES.iter().min_by_key(|(id, ..)| used.iter().filter(|u| u == id).count()).filter(|_| !used.is_empty()) {
        out += &format!("Gaya yang paling jarang dicoba belakangan ini: {id}. Pakai bila momennya cocok. ");
    }
    let mut t = topics(db, s);
    t.sort_by_key(|x| x.name != s.channel(channel).map(|c| c.name.clone()).unwrap_or_default());
    let ex: Vec<String> = t.iter().flat_map(|t| short(t).into_iter().filter(|v| v.open.as_ref().is_some_and(|o| o.words >= 3)).take(3)
        .map(|v| format!("\"{}\" dibuka dengan \"{}\"", v.title, v.open.as_ref().map_or("", |o| &o.text)))).take(6).collect();
    if !ex.is_empty() {
        out += &format!("Contoh dari video teramai, pelajari polanya dan jangan disalin: {}.", ex.join("; "));
    }
    out.trim().into()
}

/// Ringkasan untuk layar dan MCP.
pub fn report(db: &Db, s: &Settings) -> Value {
    let l = topics(db, s);
    let ch: Vec<Value> = l.iter().map(|t| json!({"name":t.name,"at":t.at,"videos":t.videos.len(),"keywords":keywords(t).keywords.iter().take(6).map(|k| k.text.clone()).collect::<Vec<_>>()})).collect();
    let n: usize = l.iter().map(|t| t.videos.len()).sum();
    json!({"channels":ch,"videos":n,"traits":traits(&l),"heard":l.iter().flat_map(|t| &t.videos).filter(|v| v.open.as_ref().is_some_and(|o| o.first >= 0.0)).count(),
        "styles":own_styles(db).into_iter().map(|(id, n, r)| json!({"id":id,"name":style_name(id),"clips":n,"ratio":r})).collect::<Vec<_>>(),"at":l.iter().filter_map(|t| t.at).max()})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(id: String, title: &str, views: f64, seconds: f64) -> Seen {
        Seen { id, title: title.into(), views, seconds, open: None }
    }

    #[test]
    fn finds_what_is_busier_inside_each_channel() {
        // Channel besar dan kecil dengan pola yang sama.
        let make = |n: &str, scale: f64| Topic { name: n.into(), videos: (0..24).map(|i| if i % 3 == 0 { seen(format!("{n}{i}"), "Kenapa dia lari?", 4.0 * scale, 28.0) } else { seen(format!("{n}{i}"), "Main bareng teman", scale, 80.0) }).collect(), ..Default::default() };
        let t = traits(&[make("besar", 1e6), make("kecil", 2000.0)]);
        assert!(t[0].ratio >= 2.0 && t.iter().find(|x| x.kind == "panjang").unwrap().label == "20 sampai 35 detik");
        assert!(t.iter().any(|x| x.label == "Judul berupa pertanyaan" && x.samples == 16));
        assert!(traits(&[Topic { videos: vec![seen("a".into(), "x?", 1.0, 20.0)], ..Default::default() }]).is_empty());
    }

    #[test]
    fn learned_hint_stays_near_the_users_choice() {
        let db = Db::open_in_memory().unwrap();
        let s = Settings { target_content_seconds: 60.0, ..Default::default() };
        let c = s.channels.iter().find(|c| c.enabled).unwrap().clone();
        assert_eq!(due(&db, &s, Utc::now()).unwrap().0, c.id);
        assert_eq!(hint(&db, &s, &c.id), Hint::default());
        let t = Topic { name: c.name.clone(), at: Some(Utc::now()), turn: 1, videos: (0..30).map(|i| if i < 10 { seen(i.to_string(), "Bos terakhir kalah", 9000.0, 28.0) } else { seen(i.to_string(), "Main santai", 1500.0, 80.0) }).collect() };
        db.set_state(&key(&c.id), &serde_json::to_string(&t).unwrap()).unwrap();
        let h = hint(&db, &s, &c.id);
        assert_eq!(h.seconds, Some(45.0));
        assert!(h.words.iter().any(|w| w.contains("bos")) && h.text.contains("20 sampai 35 detik"));
        assert_ne!(due(&db, &s, Utc::now()).map(|x| x.0), Some(c.id.clone()));
        assert_eq!(hint(&db, &Settings { seo_research_enabled: false, ..s }, &c.id), Hint::default());
    }

    #[test]
    fn learns_which_openings_work() {
        let v = json!({"events":[{"tStartMs":0,"segs":[{"utf8":"[Musik]"}]},{"tStartMs":400,"segs":[{"utf8":"Kenapa"},{"utf8":" dia","tOffsetMs":300},{"utf8":" kabur?","tOffsetMs":500}]},{"tStartMs":9000,"segs":[{"utf8":"nanti"}]}]});
        let o = opening(&v);
        assert_eq!((o.first, o.words, o.text.as_str()), (0.4, 3, "Kenapa dia kabur?"));
        assert_eq!(opening(&json!({})).first, -1.0);
        let slow = Opening { first: 4.2, words: 1, text: "Halo".into() };
        let mut t = Topic { name: "A".into(), videos: (0..30).map(|i| Seen { open: Some(if i < 10 { o.clone() } else { slow.clone() }), ..seen(i.to_string(), "Main", 90000.0 - i as f64 * 1000.0, 40.0) }).collect(), ..Default::default() };
        let tr = traits(std::slice::from_ref(&t));
        let get = |l: &str| tr.iter().find(|x| x.label == l).unwrap().ratio;
        assert!(get("Langsung bicara di detik pertama") > 2.0 && get("Dibuka dengan pertanyaan") > 2.0 && get("Dibuka dengan sapaan") < 0.5);
        // Yang sudah didengar tidak hilang saat videonya ditemukan lagi, dan yang belum didengar seimbang.
        absorb(&mut t, vec![seen("0".into(), "Main", 95000.0, 40.0)]);
        assert!(t.videos[0].open.is_some() && to_hear(&t).is_empty());
        for v in &mut t.videos {
            v.open = None;
        }
        assert_eq!(to_hear(&t), ["0", "1", "2", "10", "11", "12"]);
    }

    #[tokio::test]
    #[ignore = "memakai internet"]
    async fn hears_real_openings() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings { work_dir: d.path().into(), ytdlp_path: std::env::var("YTDLP").unwrap(), ..Default::default() };
        let db = std::sync::Arc::new(std::sync::Mutex::new(Db::open_in_memory().unwrap()));
        let c = s.channels.iter().find(|c| c.enabled).unwrap().clone();
        for _ in 0..3 {
            println!("{}", study(&db, &s, &c.id, &c.name).await.unwrap());
        }
        println!("{:#}", report(&db.lock().unwrap(), &s));
        println!("{}", hint(&db.lock().unwrap(), &s, &c.id).hook);
        assert!(topic(&db.lock().unwrap(), &c.id).videos.iter().any(|v| v.open.as_ref().is_some_and(|o| o.words > 0)));
    }

    #[test]
    fn repeated_videos_are_not_counted_twice() {
        let mut t = Topic::default();
        let v = json!({"entries":[{"id":"a","title":"x","view_count":1,"duration":10},{"id":"b","title":"channel"},{"id":"c","title":"y","view_count":2,"duration":10}]});
        assert_eq!((absorb(&mut t, read(&v)), absorb(&mut t, read(&v)), t.videos.len()), (2, 0, 2));
    }
}
