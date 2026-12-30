//! Batas cerita: di mana sebuah kalimat atau kejadian benar-benar selesai, supaya potongan tidak nanggung.

use crate::media::Word;
use crate::timeline::{Plan, Role, Segment};

/// Tempat yang wajar untuk memotong: akhir satu ucapan dan awal ucapan berikutnya.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub end: f64,
    pub next: f64,
    pub weight: f64,
}

/// Kata yang jelas masih menunggu lanjutan; berhenti sesudahnya terasa terputus.
const HANGING: &[&str] = &[
    "yang", "dan", "atau", "karena", "soalnya", "kalau", "kalo", "tapi", "terus", "jadi", "di", "ke", "dari", "untuk", "buat", "sama", "dengan", "adalah", "itu", "ini", "si", "biar", "supaya", "pas", "lagi", "mau",
    "the", "a", "and", "or", "but", "because", "if", "to", "of", "is", "so", "with", "for",
];
/// Kata yang biasa membuka pokok baru.
const OPENING: &[&str] = &["oke", "ok", "okay", "nah", "eh", "guys", "sekarang", "selanjutnya", "tadi", "lanjut", "alright", "now"];

fn bare(t: &str) -> String {
    t.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

pub fn stops(words: &[Word]) -> Vec<Stop> {
    let ends = |w: &Word| w.text.trim().ends_with(['.', '?', '!']);
    // Transkrip tanpa tanda baca hanya bisa dibaca dari jedanya.
    let marked = words.iter().filter(|w| ends(w)).count() * 40 > words.len();
    let mut l: Vec<Stop> = words.windows(2).filter_map(|p| {
        let (a, b) = (&p[0], &p[1]);
        let (gap, text) = ((b.start - a.end).max(0.0), a.text.trim());
        let mut w = gap.min(2.0) * 0.8;
        if ends(a) {
            w += if text.ends_with("..") { 0.4 } else { 1.0 };
        } else if !marked && gap >= 0.3 {
            w += 0.6;
        }
        if HANGING.contains(&bare(text).as_str()) && !ends(a) {
            w -= 0.9;
        }
        // Pertanyaan menunggu jawaban, dan tawa adalah bagian dari kejadiannya.
        if text.ends_with('?') {
            w -= 0.35;
        }
        if b.text.trim().starts_with('[') {
            w -= 0.3;
        }
        if OPENING.contains(&bare(&b.text).as_str()) {
            w += 0.3;
        }
        (w >= 0.4).then_some(Stop { end: a.end, next: b.start.max(a.end), weight: w })
    }).collect();
    if let Some(w) = words.last() {
        l.push(Stop { end: w.end, next: f64::INFINITY, weight: 1.0 });
    }
    l
}

/// Titik keluar terbaik di sekitar `t`: lebih baik sedikit lebih lama daripada berhenti di tengah kalimat.
pub fn close(l: &[Stop], t: f64, lo: f64, hi: f64) -> f64 {
    best(l.iter().map(|s| (s.end + ((s.next - s.end) * 0.6).min(0.7), s.weight)), t, lo, hi, 2.5, 15.0)
}

/// Titik masuk terbaik di sekitar `t`: mundur ke awal kalimat, bukan masuk di tengahnya.
pub fn open(l: &[Stop], t: f64, lo: f64, hi: f64) -> f64 {
    best(l.iter().filter(|s| s.next.is_finite()).map(|s| (s.next - ((s.next - s.end) * 0.4).min(0.35), s.weight)), t, lo, hi, 15.0, 2.5)
}

/// `back` dan `ahead` = sejauh mana boleh bergeser; arah yang memotong isi dihitung jauh lebih mahal.
fn best(l: impl Iterator<Item = (f64, f64)>, t: f64, lo: f64, hi: f64, back: f64, ahead: f64) -> f64 {
    let cost = |d: f64| if (d < 0.0) == (back < ahead) { d.abs() * 0.3 } else { d.abs() * 0.06 };
    l.filter(|(x, _)| *x >= lo && *x <= hi && *x >= t - back && *x <= t + ahead)
        .map(|(x, w)| (x, w - cost(x - t)))
        .max_by(|a, b| a.1.total_cmp(&b.1)).map_or(t.clamp(lo, hi), |x| x.0)
}

/// Geser setiap potongan ke batas kalimat. Lompatan yang jadi terlalu pendek ditayangkan utuh.
pub fn settle(p: &mut Plan, l: &[Stop], lo: f64, hi: f64) {
    let n = p.segments.len();
    for i in 0..n {
        let (from, to) = (if i == 0 { lo } else { p.segments[i - 1].end }, if i + 1 == n { hi } else { p.segments[i + 1].start });
        let s = &p.segments[i];
        let (a, b) = (s.start, s.end);
        // Bagian yang menyambung tidak punya potongan waktu, jadi dibiarkan.
        let start = if i == 0 || a - from > 0.05 { open(l, a, from, b - 0.5) } else { a };
        let end = if i + 1 == n || to - b > 0.05 { close(l, b, start + 0.5, to) } else { b };
        (p.segments[i].start, p.segments[i].end) = (start, end);
    }
    for i in 1..n {
        let next = p.segments[i].start;
        if next - p.segments[i - 1].end < 3.0 {
            p.segments[i - 1].end = next.max(p.segments[i - 1].end);
        }
    }
}

/// Momen yang berhenti tepat sebelum kalimatnya habis diteruskan sampai selesai, selama rekamannya masih ada.
pub fn finish(p: &mut Plan, l: &[Stop], len: f64) {
    let Some(s) = p.segments.last_mut() else { return };
    if l.iter().any(|x| s.end >= x.end - 0.01 && s.end <= x.next + 0.01) {
        return;
    }
    if let Some(x) = l.iter().find(|x| x.end > s.end && x.weight >= 0.65).filter(|x| x.end <= (s.end + 4.0).min(len)) {
        s.end = (x.end + ((x.next - x.end) * 0.6).min(0.4)).min(len);
    }
}

/// Pecah bagian yang panjang di akhir kalimat, supaya bidikannya berganti tanpa membuang isi.
pub fn pace(p: &mut Plan, l: &[Stop], shot: f64) {
    let mut out = vec![];
    for s in &p.segments {
        let mut at = s.start;
        for x in l.iter().filter(|x| x.weight >= 0.65 && x.next.is_finite()) {
            let m = (x.end + x.next) / 2.0;
            if m - at >= shot && s.end - m >= shot * 0.5 {
                out.push(Segment { start: at, end: m, ..s.clone() });
                at = m;
            }
        }
        out.push(Segment { start: at, ..s.clone() });
    }
    p.segments = out;
}

/// Rapikan satu cuplikan pendek ke kalimat utuh, paling lama `max` detik. `None` = tidak ada kalimat utuh di sana.
pub fn line(l: &[Stop], a: f64, b: f64, max: f64) -> Option<(f64, f64)> {
    let a = open(l, a, 0.0, b - 1.0);
    let whole = |x: f64| l.iter().any(|s| x >= s.end - 0.01 && x <= s.next + 0.01);
    let b = close(l, b, a + 1.5, a + max);
    (whole(b) && b - a >= 1.5).then_some((a, b))
}

/// Adegan pilihan AI menjadi rencana. Ditolak bila keluar batas, terlalu pendek atau panjang, atau membuang puncak momennya.
pub fn from_scenes(scenes: &[(f64, f64)], base: &Plan, l: &[Stop], (lo, hi): (f64, f64), want: f64) -> Option<Plan> {
    let mut at = f64::NEG_INFINITY;
    let mut segments: Vec<Segment> = vec![];
    for &(a, b) in scenes {
        if !a.is_finite() || !b.is_finite() {
            return None;
        }
        let (a, b) = (a.max(lo), b.min(hi));
        if a < at - 0.01 || b - a < 4.0 {
            return None;
        }
        at = b;
        // Puncak asli tetap ditandai di dalam adegannya.
        let mut from = a;
        for s in base.segments.iter().filter(|s| s.emphasis && s.start >= a && s.end <= b) {
            if s.start - from > 1.0 {
                segments.push(Segment { start: from, end: s.start, role: Role::Action, emphasis: false });
            }
            segments.push(Segment { start: if s.start - from > 1.0 { s.start } else { from }, ..s.clone() });
            from = s.end;
        }
        if b - from > 1.0 || segments.last().is_none_or(|s| s.end < a) {
            segments.push(Segment { start: from, end: b, role: Role::Action, emphasis: false });
        } else if let Some(s) = segments.last_mut() {
            s.end = b;
        }
    }
    let mut p = Plan { segments, ..base.clone() };
    let total = p.content_seconds();
    let kept = |s: &Segment| scenes.iter().map(|(a, b)| (b.min(s.end) - a.max(s.start)).max(0.0)).sum::<f64>();
    let peak: Vec<&Segment> = base.segments.iter().filter(|s| s.emphasis || matches!(s.role, Role::Resolution | Role::Reaction)).collect();
    let (have, all) = (peak.iter().map(|s| kept(s)).sum::<f64>(), peak.iter().map(|s| s.end - s.start).sum::<f64>());
    if total < want * 0.35 || total > want * 1.5 || have < all * 0.6 {
        return None;
    }
    settle(&mut p, l, lo, hi);
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kata sepanjang 0,4 detik tanpa jeda, seperti subtitle YouTube.
    fn words(t: &str) -> Vec<Word> {
        t.split_whitespace().enumerate().map(|(i, w)| Word { start: i as f64 * 0.4, end: (i + 1) as f64 * 0.4, text: w.into() }).collect()
    }
    fn seg(start: f64, end: f64) -> Segment {
        Segment { start, end, role: Role::Action, emphasis: false }
    }

    #[test]
    fn ends_after_the_sentence_not_inside_it() {
        let w = words("Aku mau masuk ke gua itu. Tapi pintunya terkunci karena kuncinya hilang di hutan. Oke kita cari dulu.");
        let l = stops(&w);
        // Di tengah "karena kuncinya": tunggu sampai "hutan."
        let end = close(&l, 4.2, 0.0, 100.0);
        assert!((end - 14.0 * 0.4).abs() < 0.01, "{end}");
        // Masuk di tengah kalimat kedua: mundur ke "Tapi".
        let start = open(&l, 4.2, 0.0, 100.0);
        assert!((start - 6.0 * 0.4).abs() < 0.01, "{start}");
        // Batas tetap dihormati.
        assert!((close(&l, 4.2, 0.0, 4.5) - 2.4).abs() < 0.01 && close(&l, 4.2, 3.0, 4.5) == 4.2);
    }

    #[test]
    fn waits_for_the_answer_and_reads_pauses_without_punctuation() {
        let w = words("Kok bisa hilang begitu? Dicuri orang. Selesai sudah ya.");
        let l = stops(&w);
        assert!((close(&l, 1.6, 0.0, 9.0) - 6.0 * 0.4).abs() < 0.01);
        let mut w = words(&"kata ".repeat(40));
        for x in &mut w[20..] {
            x.start += 0.8;
            x.end += 0.8;
        }
        let l = stops(&w);
        assert_eq!(l.len(), 2);
        assert!(close(&l, 7.0, 0.0, 99.0) >= 8.0);
        assert!(stops(&[]).is_empty() && close(&[], 3.0, 0.0, 9.0) == 3.0);
    }

    #[test]
    fn settles_jumps_but_leaves_joined_parts() {
        let w = words(&"satu dua tiga empat lima. ".repeat(40));
        let l = stops(&w);
        let mut p = Plan { segments: vec![seg(3.0, 9.0), seg(9.0, 15.1), seg(40.3, 50.7)], ..Default::default() };
        settle(&mut p, &l, 0.0, 80.0);
        let on = |t: f64| ((t / 2.0).round() * 2.0 - t).abs() < 0.02;
        let s = &p.segments;
        assert!(on(s[0].start) && s[0].end == 9.0 && s[1].start == 9.0 && on(s[1].end) && on(s[2].start) && on(s[2].end), "{s:?}");
        assert!(s[0].start <= 3.0 && s[1].end >= 15.1 && s[2].start <= 40.3 && s[2].end >= 50.7);
        // Batas akhir di tengah kalimat: berhenti di kalimat sebelumnya.
        let mut q = Plan { segments: vec![seg(4.0, 21.2)], ..Default::default() };
        settle(&mut q, &l, 0.0, 21.2);
        assert!(on(q.segments[0].end) && q.segments[0].end <= 21.2, "{:?}", q.segments);
        pace(&mut p, &l, 5.0);
        assert!(p.segments.len() > 3 && p.segments.iter().all(|s| s.end > s.start));
    }

    #[test]
    fn last_sentence_is_heard_to_the_end() {
        let l = stops(&words(&"satu dua tiga empat lima. ".repeat(10)));
        let last = |end: f64, len: f64| { let mut p = Plan { segments: vec![seg(4.0, end)], ..Default::default() }; finish(&mut p, &l, len); p.segments[0].end };
        assert!((last(19.1, 20.3) - 20.0).abs() < 0.35 && last(19.1, 20.3) >= 19.9);
        assert_eq!(last(19.1, 19.3), 19.1, "rekamannya habis");
        assert_eq!(last(18.0, 20.0), 18.0, "sudah di akhir kalimat");
    }

    #[test]
    fn scenes_are_checked() {
        let l = stops(&words(&"satu dua tiga empat lima. ".repeat(100)));
        let mut peak = seg(60.0, 70.0);
        peak.emphasis = true;
        let base = Plan { segments: vec![seg(50.0, 60.0), peak], ..Default::default() };
        let p = from_scenes(&[(20.0, 40.0), (50.0, 90.0)], &base, &l, (0.0, 200.0), 60.0).unwrap();
        assert!(p.segments.iter().any(|s| s.emphasis && s.start == 60.0) && p.segments.windows(2).all(|w| w[0].end <= w[1].start + 1e-9), "{:?}", p.segments);
        for bad in [vec![(100.0, 160.0)], vec![(60.0, 71.0)], vec![(50.0, 90.0), (20.0, 40.0)], vec![(0.0, 199.0)], vec![(f64::NAN, 80.0)]] {
            assert!(from_scenes(&bad, &base, &l, (0.0, 200.0), 60.0).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn teasers_are_whole_sentences() {
        let l = stops(&words(&"satu dua tiga empat lima. ".repeat(10)));
        let (a, b) = line(&l, 4.6, 7.3, 7.0).unwrap();
        assert!(((a - 4.0).abs() < 0.01) && ((b - 8.0).abs() < 0.01), "{a} {b}");
        assert!(line(&stops(&words(&"tanpa ".repeat(50))), 4.0, 7.0, 7.0).is_none());
    }
}
