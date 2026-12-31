//! SEO klip: riset kata kunci dari metadata publik YouTube, skor yang bisa dijelaskan, dan perapian
//! judul/hashtag. Skor adalah daftar periksa praktik umum, bukan ramalan algoritma.

use crate::copywriting::ClipCopy;
use crate::proc;
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Research {
    pub query: String,
    pub at: Option<DateTime<Utc>>,
    /// Kata/frasa yang sering muncul di video ramai untuk topik ini.
    pub keywords: Vec<Keyword>,
    pub hashtags: Vec<String>,
    pub videos: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Keyword {
    pub text: String,
    pub videos: usize,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    pub ok: bool,
    pub points: u32,
    pub max: u32,
    pub label: String,
    pub tip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub score: u32,
    pub checks: Vec<Check>,
}

pub const KEYWORD_CHECK: &str = "Kata kunci yang dicari";

const STOP: &[&str] = &[
    "yang", "dan", "di", "ke", "dari", "ini", "itu", "untuk", "dengan", "ada", "aku", "gw", "gue", "lu", "kamu", "kita", "jadi", "pada",
    "the", "and", "of", "to", "a", "in", "is", "for", "on", "with", "my", "you", "shorts", "short", "live", "video", "full", "part", "ep",
    "episode", "streaming", "stream", "official", "vs", "i", "at", "it",
];

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '#'))
        .filter(|w| w.chars().count() > 2 && !w.starts_with('#') && !STOP.contains(w) && !w.chars().all(|c| c.is_ascii_digit()))
        .map(String::from)
        .collect()
}

/// Kueri pendek dari judul sumber: nama kanal + dua kata paling khas.
pub fn query_for(source_title: &str, channel: &str) -> String {
    let ch: HashSet<String> = tokens(channel).into_iter().collect();
    let mut seen = HashSet::new();
    let extra: Vec<String> = tokens(source_title).into_iter().filter(|w| !ch.contains(w) && seen.insert(w.clone())).take(3).collect();
    format!("{channel} {}", extra.join(" ")).trim().to_string()
}

pub fn analyze_results(query: &str, v: &Value) -> Research {
    let mut words: HashMap<String, (usize, f64)> = HashMap::new();
    let mut tags: HashMap<String, f64> = HashMap::new();
    let mut n = 0;
    for e in v["entries"].as_array().into_iter().flatten() {
        let title = e["title"].as_str().unwrap_or("");
        if title.is_empty() {
            continue;
        }
        n += 1;
        let weight = (e["view_count"].as_f64().unwrap_or(0.0) + 10.0).log10();
        let t = tokens(title);
        let mut uniq: HashSet<String> = t.iter().cloned().collect();
        uniq.extend(t.windows(2).map(|w| w.join(" ")));
        for w in uniq {
            let x = words.entry(w).or_default();
            x.0 += 1;
            x.1 += weight;
        }
        for h in title.split_whitespace().filter(|w| w.starts_with('#') && w.len() > 3) {
            let h: String = h.to_lowercase().chars().enumerate().filter(|(i, c)| *i == 0 || c.is_alphanumeric()).map(|(_, c)| c).collect();
            *tags.entry(h).or_default() += weight;
        }
    }
    let mut keywords: Vec<Keyword> = words
        .into_iter()
        .filter(|(_, (c, _))| *c >= 2)
        .map(|(text, (videos, s))| Keyword { score: s * if text.contains(' ') { 1.4 } else { 1.0 }, text, videos })
        .collect();
    keywords.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.text.cmp(&b.text)));
    keywords.truncate(15);
    let mut hashtags: Vec<(String, f64)> = tags.into_iter().filter(|(h, _)| h != "#shorts" && h != "#short").collect();
    hashtags.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    Research { query: query.into(), at: Some(Utc::now()), keywords, hashtags: hashtags.into_iter().take(10).map(|h| h.0).collect(), videos: n }
}

/// Hasil pencarian YouTube apa adanya: judul, penonton, dan durasi.
pub async fn search(ytdlp: &str, query: &str) -> Result<Value> {
    list(ytdlp, &format!("ytsearch30:{query}"), 30).await
}

pub async fn list(ytdlp: &str, target: &str, max: usize) -> Result<Value> {
    let mut c = proc::cmd(ytdlp);
    c.args(["--flat-playlist", "-J", "--no-warnings", "-I", &format!("1:{max}"), "--"]).arg(target);
    let out = proc::run(c, Duration::from_secs(90), "riset kata kunci").await?;
    Ok(serde_json::from_slice(&out.stdout)?)
}

pub async fn research(ytdlp: &str, query: &str) -> Result<Research> {
    Ok(analyze_results(query, &search(ytdlp, query).await?))
}

/// Tambahkan kata kunci dan hashtag riset hanya bila relevan dengan isi klip.
/// Kata yang terlalu umum untuk ditempelkan ke judul.
const GENERIC: &[&str] = &["game", "games", "gaming", "gameplay", "live", "video", "shorts", "viral", "indonesia"];

pub fn optimize(copy: &mut ClipCopy, r: &Research, context: &str) {
    let ctx: HashSet<String> = tokens(context).into_iter().collect();
    let relevant = |k: &str| {
        let t = tokens(k);
        !t.is_empty() && t.iter().all(|w| ctx.contains(w))
    };
    let title_l = copy.title.to_lowercase();
    let have: HashSet<String> = tokens(&copy.title).into_iter().collect();
    if !r.keywords.iter().take(5).any(|k| title_l.contains(&k.text))
        && let Some(k) = r.keywords.iter().take(8).find(|k| relevant(&k.text) && !GENERIC.contains(&k.text.as_str()) && !tokens(&k.text).iter().any(|w| have.contains(w)))
        && copy.title.chars().count() + k.text.chars().count() + 3 <= 70
    {
        copy.title = format!("{} | {}", copy.title, capitalize(&k.text));
    }
    let shorts = copy.hashtags.iter().position(|h| h == "#shorts").map(|i| copy.hashtags.remove(i));
    let compact: String = context.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    for h in &r.hashtags {
        let bare = h.trim_start_matches('#');
        if copy.hashtags.len() < 5 && !copy.hashtags.contains(h) && bare.len() > 2 && compact.contains(bare) {
            copy.hashtags.push(h.clone());
        }
    }
    copy.hashtags.extend(shorts);
}

/// Kata kunci dan hashtag riset yang benar-benar masuk ke teks klip, untuk ditunjukkan di catatan automation.
pub fn used(copy: &ClipCopy, r: &Research) -> Vec<String> {
    let all = format!(" {} ", tokens(&format!("{} {}", copy.title, copy.description.split("\n\n").next().unwrap_or(""))).join(" "));
    let mut out: Vec<String> = vec![];
    for k in r.keywords.iter().map(|k| &k.text).filter(|k| all.contains(&format!(" {k} "))) {
        if !out.iter().any(|o| o.split(' ').any(|w| k.split(' ').any(|x| x == w))) {
            out.push(k.clone());
        }
    }
    out.extend(r.hashtags.iter().filter(|h| copy.hashtags.contains(h)).cloned());
    out.truncate(8);
    out
}

/// Hanya kata kunci dan hashtag yang memang ada hubungannya dengan isi klip.
pub fn relevant(r: &Research, context: &str) -> Research {
    let words: HashSet<String> = tokens(context).into_iter().collect();
    let compact: String = context.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let mut r = r.clone();
    r.keywords.retain(|k| k.text.split(' ').all(|w| words.contains(w)));
    r.hashtags.retain(|h| h.len() > 3 && compact.contains(h.trim_start_matches('#')));
    r
}

/// Gabungkan riset topik dengan riset channel; yang topik didahulukan.
pub fn merge(a: Option<Research>, b: Option<Research>) -> Option<Research> {
    let (Some(mut a), Some(b)) = (a.clone(), b.clone()) else { return a.or(b) };
    for k in b.keywords {
        if !a.keywords.iter().any(|x| x.text == k.text) {
            a.keywords.push(k);
        }
    }
    for h in b.hashtags {
        if !a.hashtags.contains(&h) {
            a.hashtags.push(h);
        }
    }
    a.videos += b.videos;
    Some(a)
}

fn capitalize(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn score(title: &str, hook: &str, description: &str, hashtags: &[String], duration_s: f64, r: Option<&Research>) -> Report {
    let mut checks = vec![];
    let mut add = |ok: bool, max: u32, label: &str, tip: &str| {
        checks.push(Check { ok, points: if ok { max } else { 0 }, max, label: label.into(), tip: if ok { String::new() } else { tip.into() } })
    };
    let n = title.chars().count();
    add((20..=70).contains(&n), 20, "Panjang judul", "Buat judul 20–70 karakter supaya tidak terpotong.");
    let caps = title.chars().filter(|c| c.is_uppercase()).count();
    let letters = title.chars().filter(|c| c.is_alphabetic()).count().max(1);
    add(caps * 2 <= letters, 10, "Judul terbaca wajar", "Kurangi huruf kapital semua.");
    let hw = hook.split_whitespace().count();
    // Klip tanpa teks judul memang sengaja, bukan kekurangan.
    if hw > 0 {
        add((2..=9).contains(&hw), 20, "Hook singkat", "Pakai hook 2–9 kata agar selesai dalam tiga detik pertama.");
    }
    add((20.0..=75.0).contains(&duration_s), 15, "Durasi", "Durasi 20–75 detik lebih mudah ditonton sampai habis.");
    add((3..=6).contains(&hashtags.len()), 10, "Jumlah hashtag", "Pakai 3–6 hashtag yang relevan.");
    let first: String = description.lines().next().unwrap_or("").into();
    add(first.chars().count() >= 20, 10, "Deskripsi", "Isi baris pertama deskripsi dengan konteks momen.");
    if let Some(r) = r.filter(|r| !r.keywords.is_empty()) {
        let all = format!("{title} {description}").to_lowercase();
        add(r.keywords.iter().take(8).any(|k| all.contains(&k.text)), 15, KEYWORD_CHECK,
            &format!("Coba sebut salah satu: {}.", r.keywords.iter().take(4).map(|k| k.text.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let max: u32 = checks.iter().map(|c| c.max).sum();
    let got: u32 = checks.iter().map(|c| c.points).sum();
    Report { score: (got * 100 + max / 2) / max, checks }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn r() -> Research {
        analyze_results("windah", &json!({"entries":[
            {"title":"Windah main horor seram #windah #horor","view_count":1_000_000},
            {"title":"Main horor bareng windah #horor","view_count":500_000},
            {"title":"Resep rendang #masak","view_count":10}]}))
    }

    #[test]
    fn research_ranks_repeated_terms() {
        let r = r();
        assert!(r.keywords.iter().any(|k| k.text == "main horor"));
        assert!(!r.keywords.iter().any(|k| k.text.contains("rendang")));
        assert_eq!(r.hashtags[0], "#horor");
    }

    #[test]
    fn optimize_stays_relevant() {
        let mut c = ClipCopy { title: "Akhirnya menang juga".into(), description: "x".into(), hashtags: vec!["#gaming".into(), "#shorts".into()] };
        optimize(&mut c, &r(), "Windah main horor sampai menang");
        assert!(c.title.to_lowercase().contains("horor"), "{}", c.title);
        assert!(c.hashtags.contains(&"#horor".to_string()) && !c.hashtags.contains(&"#masak".to_string()));
        assert_eq!(c.hashtags.last().unwrap(), "#shorts");
    }

    #[test]
    fn used_lists_only_what_is_in_the_text() {
        let c = ClipCopy { title: "Main horor sendirian".into(), description: "x".into(), hashtags: vec!["#horor".into(), "#lucu".into()] };
        assert_eq!(used(&c, &r()), ["main horor", "#horor"]);
    }

    #[test]
    fn score_explains_problems() {
        let bad = score("WOW", "", "", &[], 95.0, None);
        assert!(bad.score < 30 && bad.checks.iter().any(|c| !c.tip.is_empty()));
        let tags: Vec<String> = ["#a", "#b", "#c"].map(String::from).to_vec();
        let ok = score("Akhirnya menang main horor", "Akhirnya menang juga!", "Momen seru dari live kemarin.", &tags, 55.0, Some(&r()));
        assert_eq!(ok.score, 100);
    }
}
