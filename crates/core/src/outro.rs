//! Gaya penutup klip: latar bergerak, wajah streamer yang masih bereaksi, dan tulisan yang bisa diubah.

use crate::config::Settings;
use crate::editor::{Doc, Look, TextItem, TextStyle, VideoItem, snap};
use crate::facecam::{self, Cam};
use crate::render::{self, MediaInfo};
use crate::proc;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const RANDOM: &str = "acak";
/// Layar hitam dengan dua baris teks; juga dipakai saat merender lewat FilmCraft.
pub const PLAIN: &str = "polos";

struct Style {
    id: &'static str,
    name: &'static str,
    /// Warna baris pertama, baris terakhir, nama akun, tombol, dan tulisan tombol.
    text: &'static str,
    accent: &'static str,
    brand: &'static str,
    button: &'static str,
    label: &'static str,
    /// Latar label nama: warna dan kepekatan 0–255.
    chip: (&'static str, u8),
}

const STYLES: [Style; 7] = [
    Style { id: "sinematik", name: "Sinematik", text: "#ffffff", accent: "#ffffff", brand: "#ffffff", button: "ff2e43", label: "#ffffff", chip: ("ffffff", 38) },
    Style { id: "penuh", name: "Layar penuh", text: "#ffffff", accent: "#ffd84d", brand: "#ffffff", button: "ffd84d", label: "#16130a", chip: ("ffffff", 34) },
    Style { id: "neon", name: "Neon", text: "#ffffff", accent: "#7df9ff", brand: "#ffffff", button: "7df9ff", label: "#061018", chip: ("ffffff", 26) },
    Style { id: "glitch", name: "Glitch", text: "#ffffff", accent: "#ff3b5c", brand: "#ffffff", button: "ffffff", label: "#0a0a0f", chip: ("ffffff", 34) },
    Style { id: "foto", name: "Foto jatuh", text: "#1a191d", accent: "#e0332b", brand: "#ffffff", button: "ffffff", label: "#1a191d", chip: ("1a191d", 255) },
    Style { id: "sorot", name: "Sorot", text: "#ffffff", accent: "#ffb547", brand: "#ffffff", button: "ffb547", label: "#1a1206", chip: ("ffffff", 26) },
    Style { id: "aurora", name: "Aurora", text: "#ffffff", accent: "#b8ffe4", brand: "#ffffff", button: "ffffff", label: "#12203a", chip: ("ffffff", 44) },
];

/// Susunan pada kanvas 1080×1920; bagian bawah dibiarkan kosong karena tertutup tombol Shorts dan Reels.
const CARD: (u32, u32) = (860, 820);
const CARD_Y: f64 = 610.0;
const TEXT_Y: f64 = 1150.0;
const CHIP: (u32, u32) = (800, 136);
const CHIP_Y: f64 = 1438.0;
const BUTTON: (u32, u32) = (250, 96);
/// Saat label nama masuk (detik).
const CHIP_IN: f64 = 0.3;

/// Pilihan untuk layar pengaturan.
pub fn list() -> Value {
    let mut l = vec![json!({"id":RANDOM,"name":"Acak"})];
    l.extend(STYLES.iter().map(|s| json!({"id":s.id,"name":s.name})));
    l.push(json!({"id":PLAIN,"name":"Polos"}));
    json!(l)
}

fn pick(choice: &str, seed: u64) -> Option<&'static Style> {
    if choice == PLAIN {
        return None;
    }
    // Gaya yang tidak dikenal diperlakukan sebagai acak.
    STYLES.iter().find(|s| s.id == choice).or(Some(&STYLES[seed as usize % STYLES.len()]))
}

pub struct Outro<'a> {
    pub src: &'a Path,
    pub info: &'a MediaInfo,
    pub cam: Option<Cam>,
    /// Awal reaksi yang diputar di penutup.
    pub at: f64,
    pub dur: f64,
    pub seed: u64,
}

/// Tambahkan penutup ke ujung dokumen.
pub async fn push(settings: &Settings, d: &mut Doc, o: Outro<'_>, work: &Path) -> Result<()> {
    let end = d.video_end();
    let (call, brand) = (settings.outro_text.trim(), settings.outro_brand.trim());
    let Some(st) = pick(&settings.outro_style, o.seed) else {
        d.push_video(VideoItem { zoom: 1.0, ..VideoItem::new(String::new(), o.dur, o.dur, Look::Cover, false) });
        let text = |t: &str, size: f64, y: f64| TextItem { outline: false, ..TextItem::new(t, end, o.dur, size, y) };
        if !brand.is_empty() {
            d.push_text(TextItem { color: "#ffd60a".into(), ..text(brand, 130.0, 0.45) });
        }
        if !call.is_empty() {
            d.push_text(text(call, 56.0, 0.54));
        }
        return Ok(());
    };
    let bg = background(settings, st, &o, !brand.is_empty(), work).await?;
    d.push_video(VideoItem::new(bg.to_string_lossy().into_owned(), o.dur, o.dur, Look::Cover, false));
    let put = |d: &mut Doc, t: &str, at: f64, dur: f64, size: f64, x: f64, y: f64, color: &str, anim: &str| {
        let style = TextStyle { x: x / 1080.0, anim: anim.into(), ..Default::default() };
        d.push_text(TextItem { color: color.into(), outline: false, style, ..TextItem::new(t, end + at, dur, size, y / 1920.0) });
    };
    let lines = balance(call);
    let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
    let size = (940.0 / (0.56 * widest)).min(138.0);
    for (i, l) in lines.iter().enumerate() {
        let at = snap(0.12 + 0.1 * i as f64);
        let y = TEXT_Y + (i as f64 - (lines.len() as f64 - 1.0) / 2.0) * size * 1.1 + 20.0;
        put(d, l, at, o.dur - at, size, 540.0, y, if i + 1 == lines.len() { st.accent } else { st.text }, "slide");
    }
    if !brand.is_empty() {
        let (at, tap) = (snap(CHIP_IN), tap(o.dur));
        let left = 540.0 - CHIP.0 as f64 / 2.0;
        let button = left + CHIP.0 as f64 - 20.0 - BUTTON.0 as f64;
        let size = (430.0 / (0.56 * brand.chars().count() as f64)).min(58.0);
        put(d, brand, at, o.dur - at, size, (left + 30.0 + button) / 2.0, CHIP_Y, st.brand, "slide");
        let x = button + BUTTON.0 as f64 / 2.0;
        put(d, "Ikuti", at, tap - at, 46.0, x, CHIP_Y, st.label, "slide");
        put(d, "Diikuti", tap, o.dur - tap, 46.0, x, CHIP_Y, "#ffffff", "");
    }
    Ok(())
}

/// Saat tombol "ditekan".
fn tap(dur: f64) -> f64 {
    snap(dur * 0.58)
}

/// Bagi ajakan jadi baris yang panjangnya seimbang.
fn balance(text: &str) -> Vec<String> {
    balanced(text, match text.chars().count() { 0..=14 => 1, 15..=40 => 2, _ => 3 })
}

pub fn balanced(text: &str, n: usize) -> Vec<String> {
    let w: Vec<&str> = text.split_whitespace().collect();
    if w.is_empty() {
        return vec![];
    }
    let n = n.min(w.len());
    // Coba semua titik potong; kalimatnya pendek.
    fn go(w: &[&str], n: usize) -> (usize, Vec<String>) {
        let all = w.join(" ");
        if n <= 1 {
            return (all.chars().count(), vec![all]);
        }
        (1..=w.len() + 1 - n).map(|k| {
            let (a, (m, mut l)) = (w[..k].join(" "), go(&w[k..], n - 1));
            let m = m.max(a.chars().count());
            l.insert(0, a);
            (m, l)
        }).min_by_key(|x| x.0).unwrap_or((all.chars().count(), vec![all]))
    }
    go(&w, n).1
}

/// Contoh gerak satu gaya untuk layar pengaturan.
pub async fn sample(settings: &Settings, clip: Option<(PathBuf, Option<Cam>)>, seed: u64, work: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(work)?;
    let (src, cam) = match clip {
        Some(c) => c,
        None => (figure(settings, work).await?, Some([0.25, 0.05, 0.5, 0.9])),
    };
    let info = render::probe(settings, &src).await?;
    let mut d = Doc::default();
    let dur = 2.4;
    push(settings, &mut d, Outro { src: &src, info: &info, cam, at: (info.duration - dur - 1.0).max(0.0), dur, seed }, work).await?;
    let out = work.join(format!("contoh-{seed}.mp4"));
    render::render_doc(settings, &d, None, &out, work).await?;
    Ok(std::path::absolute(out)?)
}

/// Sosok sederhana untuk contoh selama belum ada klip.
async fn figure(settings: &Settings, work: &Path) -> Result<PathBuf> {
    let out = work.join("sosok.mp4");
    let head = "lt(hypot(X-640,(Y-290)*0.9),150)";
    let body = "lt(hypot((X-640)*0.62,Y-760),290)";
    let g = format!("nullsrc=s=1280x720:r=30:d=4,format=gbrp,geq=r='if({head},242,if({body},52,24+Y/12))':g='if({head},190,if({body},84,28+Y/14))':b='if({head},150,if({body},160,60+Y/9))',trim=end_frame=1,loop=-1:1:0,setpts=N/30/TB,trim=0:4,format=yuv420p");
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-f", "lavfi", "-i", &g, "-t", "4", "-c:v", "libx264", "-preset", "veryfast"]).arg(&out);
    proc::run(c, Duration::from_secs(60), "FFmpeg contoh").await?;
    Ok(out)
}

/// Gambar sekali lalu diputar terus; menghitung `geq` di tiap frame terlalu lambat.
fn still(size: (u32, u32), fmt: &str, geq: &str) -> String {
    format!("nullsrc=s={}x{}:r=30,format={fmt},geq={geq},trim=end_frame=1,loop=-1:1:0,setpts=N/30/TB", size.0, size.1)
}

/// Jarak ke tepi persegi membulat; negatif di dalam.
fn edge(w: u32, h: u32, r: u32) -> String {
    let (ax, ay) = (w / 2 - r, h / 2 - r);
    format!("(hypot(max(abs(X-W/2)-{ax},0),max(abs(Y-H/2)-{ay},0))-{r})")
}

/// Persegi membulat polos.
fn plate(w: u32, h: u32, r: u32, color: &str, alpha: u8) -> String {
    let c = |i: usize| u8::from_str_radix(&color[i * 2..i * 2 + 2], 16).unwrap_or(0);
    still((w, h), "rgba", &format!("r={}:g={}:b={}:a='{alpha}*clip(0.5-{},0,1)'", c(0), c(1), c(2), edge(w, h, r)))
}

fn mask(w: u32, h: u32, r: u32) -> String {
    still((w, h), "gray", &format!("lum='255*clip(0.5-{},0,1)'", edge(w, h, r)))
}

/// Bayangan lembut di belakang kartu.
fn shadow(w: u32, h: u32, r: u32) -> String {
    let (ow, oh) = (w + 240, h + 240);
    still((ow, oh), "rgba", &format!("r=0:g=0:b=0:a='150*exp(-max({},0)/42)'", edge(w, h, r)))
}

async fn background(settings: &Settings, st: &Style, o: &Outro<'_>, chip: bool, work: &Path) -> Result<PathBuf> {
    let style = st.id;
    let out = work.join(format!("outro-{style}.mp4"));
    let (iw, ih) = (o.info.width as f64, o.info.height as f64);
    let cam = o.cam.unwrap_or([0.3, 0.1, 0.4, 0.8]);
    let crop = |w: u32, h: u32| {
        let [x, y, cw, ch] = facecam::fit(cam, iw, ih, w as f64 / h as f64);
        format!("crop={cw}:{ch}:{x}:{y},scale={w}:{h}:flags=lanczos,setsar=1")
    };
    let (cw, ch) = CARD;
    let dur = o.dur;
    let input = format!("[0:v]fps=30,setpts=PTS-STARTPTS,tpad=stop_mode=clone:stop_duration={dur:.3}");
    // Gambar di dalam kartu mendekat pelan, kartunya sendiri tetap diam.
    let push = |w: u32, h: u32, k: f64| format!("scale=w='2*trunc({w}*(1+{k}*t/{dur:.3})/2)':h='2*trunc({h}*(1+{k}*t/{dur:.3})/2)':eval=frame:flags=bicubic,crop={w}:{h}:(iw-ow)/2:(ih-oh)/2");
    let card = |from: &str, r: u32| format!("{from}{},{},format=rgba[ca];{}[cm];[ca][cm]alphamerge,fade=t=in:st=0:d=0.16:alpha=1[c]", crop(cw, ch), push(cw, ch, 0.09), mask(cw, ch, r));
    // Kartu naik sedikit sambil muncul.
    let rise = format!("{CARD_Y}-h/2+90*exp(-13*t)");
    let place = format!("{}[sh];[r][sh]overlay=x='(W-w)/2':y='{rise}':eval=frame[r1];[r1][c]overlay=x='(W-w)/2':y='{rise}':eval=frame", shadow(cw, ch, 56));
    // Latar dari warna rekaman sendiri: diburamkan habis dan diangkat supaya adegan gelap tidak jadi hitam pekat.
    let soft = "scale=108:192,gblur=sigma=26:steps=3,eq=saturation=1.7,lutrgb=r='26+val*0.62':g='24+val*0.55':b='34+val*0.62',scale=1080:1920:flags=bicubic";
    let main = match style {
        "penuh" => {
            let shade = still((1080, 1920), "rgba", "r=0:g=0:b=0:a='255*clip((Y/H-0.33)*3.4,0,1)'");
            format!("{input},{},eq=contrast=1.08:saturation=1.15,{},pad=1080:1920:0:0:color=black,setsar=1[r];{shade}[s];[r][s]overlay=0:0", crop(1080, 1240), push(1080, 1240, 0.14))
        }
        "neon" => {
            let dark = still((1080, 1920), "gbrp", "r='7+30*exp(-pow(hypot(X-160,Y-300)/620,2))':g='6+16*exp(-pow(hypot(X-960,Y-1150)/700,2))':b='16+44*exp(-pow(hypot(X-160,Y-300)/620,2))+34*exp(-pow(hypot(X-960,Y-1150)/700,2))'");
            let (gw, gh) = (cw + 200, ch + 200);
            let e = edge(cw, ch, 56);
            let glow = still((gw, gh), "rgba", &format!("r='150+105*sin(atan2(Y-H/2,X-W/2))':g='120-110*sin(atan2(Y-H/2,X-W/2))':b=255:a='255*max(exp(-abs({e})/26)*0.8,clip(6-abs({e}-3),0,1))'"));
            // Dua warna bertukar tempat bergantian supaya cahayanya terasa mengalir.
            format!("{dark}[r0];{glow},split[g1][g2];[g2]hflip,vflip,fade=t=in:st=0.3:d=0.8:alpha=1[g3];\
[r0][g1]overlay=x='(W-w)/2':y='{CARD_Y}-h/2':enable='gt(t,0.3)+between(t,0.06,0.1)+between(t,0.17,0.23)'[r1];[r1][g3]overlay=x='(W-w)/2':y='{CARD_Y}-h/2'[r2];\
{};[r2][c]overlay=x='(W-w)/2':y='{CARD_Y}-h/2'", card(&format!("{input},"), 56))
        }
        "glitch" => {
            let burst = "between(t,0,0.17)+between(t,0.62,0.7)+between(t,1.2,1.3)+between(t,1.72,1.78)";
            format!("{input},split[p0][p1];[p0]{},{soft},hue=s=0.25,drawgrid=w=iw:h=8:t=2:c=black@0.25,setsar=1[r];{};{place}[g];[g]split=3[a][s1][s2];\
[s1]rgbashift=rh=-24:bh=24[x1];[a][x1]overlay=enable='{burst}'[y1];[s2]crop=1080:110:0:520,rgbashift=rh=30:bh=-30[x2];\
[y1][x2]overlay=x=70:y=520:enable='{burst}'", crop(540, 540), card("[p1]", 20))
        }
        "foto" => {
            let paper = still((1080, 1920), "gbrp", "r='243-14*hypot(X-W/2,Y-700)/1300':g='238-16*hypot(X-W/2,Y-700)/1300':b='228-18*hypot(X-W/2,Y-700)/1300'");
            let (fw, fh) = (cw - 60, ch - 120);
            // Foto jatuh, terayun sebentar, lalu diam sedikit miring.
            let rot = "rotate=a='(-4-22*exp(-6*t)*cos(13*t))*PI/180':c=black@0:ow='2*trunc(hypot(iw,ih)/2)':oh=ow";
            let y = format!("{CARD_Y}-h/2-900*exp(-14*t)");
            format!("{paper}[r];{}[sh0];[sh0]{rot}[sh];{input},{},{},pad={cw}:{ch}:30:30:color=0xfffdf8,format=rgba,{rot}[c];\
[r][sh]overlay=x='(W-w)/2':y='{y}+14':eval=frame[r1];[r1][c]overlay=x='(W-w)/2':y='{y}':eval=frame", shadow(cw, ch, 8).replace("150*", "90*"), crop(fw, fh), push(fw, fh, 0.08))
        }
        "sorot" => {
            let f = 720;
            let dark = still((1080, 1920), "gbrp", &format!("r='11+40*exp(-pow(hypot(X-W/2,Y-{CARD_Y})/560,2))':g='10+30*exp(-pow(hypot(X-W/2,Y-{CARD_Y})/560,2))':b='12+16*exp(-pow(hypot(X-W/2,Y-{CARD_Y})/560,2))'"));
            let arc = still((860, 860), "rgba", "r=255:g=181:b=71:a='255*clip(4-abs(hypot(X-W/2,Y-H/2)-404),0,1)*pow(mod(atan2(Y-H/2,X-W/2)+2*PI,2*PI)/(2*PI),1.6)'");
            format!("{dark}[d];{arc},rotate=a='-1.2+4.2*t+2*(1-exp(-4*t))':c=black@0[ar];{input},{},{},format=rgba[ca];{}[cm];[ca][cm]alphamerge,fade=t=in:st=0:d=0.2:alpha=1[c];\
[d][ar]overlay=x='(W-w)/2':y='{CARD_Y}-h/2'[b];[b][c]overlay=x='(W-w)/2':y='{rise}':eval=frame", crop(f, f), push(f, f, 0.1), mask(f, f, f / 2))
        }
        "aurora" => {
            // Dihitung sendiri di ukuran kecil: filter `gradients` belum lengkap di FFmpeg 4 dan macet di FFmpeg 6.
            let at = "clip(0.5+((X/W-0.5)*cos(0.9+1.35*T)*0.56+(Y/H-0.5)*sin(0.9+1.35*T))/1.1,0,1)*3";
            let mix = |c: [u32; 4]| (0..4).map(|i| format!("{}*max(1-abs({at}-{i}),0)", c[i])).collect::<Vec<_>>().join("+");
            format!("nullsrc=s=54x96:r=30,format=gbrp,geq=r='{}':g='{}':b='{}',scale=1080:1920:flags=bicubic,setsar=1[r];{};{place}",
                mix([11, 58, 15, 26]), mix([27, 42, 127, 17]), mix([58, 158, 134, 64]), card(&format!("{input},"), 56))
        }
        _ => format!("{input},split[p0][p1];[p0]{},{soft},setsar=1[r];{};{place}", crop(540, 540), card("[p1]", 56)),
    };
    let chip = if chip {
        let (kw, kh) = CHIP;
        let (bw, bh) = BUTTON;
        let tap = tap(dur);
        // Label masuk berbarengan dengan tulisannya; tombol mengecil sesaat waktu ditekan lalu berganti warna.
        let y = |h: u32| format!("{CHIP_Y}-{}+46*(1-min(max((t-{CHIP_IN})/0.25,0),1))", h / 2);
        let x = 540 + kw / 2 - 20 - bw / 2;
        let press = format!("(1-0.1*exp(-pow((t-{tap:.3})/0.05,2)))");
        format!("[m0];{}[k0];{}[k1];[k0][k1]overlay=0:0:format=auto,fade=t=in:st={CHIP_IN}:d=0.25:alpha=1[k];[m0][k]overlay=x=(W-w)/2:y='{}':eval=frame:enable='gte(t,{CHIP_IN})'[m1];\
{},fade=t=in:st={CHIP_IN}:d=0.25:alpha=1,scale=w='2*trunc({bw}*{press}/2)':h='2*trunc({bh}*{press}/2)':eval=frame[b0];{}[b1];\
[m1][b0]overlay=x='{x}-w/2':y='{}+({bh}-h)/2':eval=frame:enable='between(t,{CHIP_IN},{tap:.3})'[m2];[m2][b1]overlay=x='{x}-w/2':y='{CHIP_Y}-h/2':enable='gt(t,{tap:.3})'",
            plate(kw, kh, kh / 2, st.chip.0, st.chip.1), plate(kw, kh, kh / 2, "000000", 40), y(kh), plate(bw, bh, bh / 2, st.button, 255), plate(bw, bh, bh / 2, "5a5a62", 235), y(bh))
    } else {
        String::new()
    };
    let fc = format!("{main}{chip},trim=0:{dur:.3},setsar=1,format=yuv420p[v]");
    let mut c = proc::cmd(&settings.ffmpeg_path);
    c.args(["-v", "error", "-y", "-ss", &format!("{:.3}", o.at), "-t", &format!("{dur:.3}"), "-i"])
        .arg(o.src)
        .args(["-filter_complex", &fc, "-map", "[v]", "-an", "-t", &format!("{dur:.3}"), "-c:v", "libx264", "-preset", "veryfast", "-crf", "16"])
        .arg(&out);
    proc::run(c, Duration::from_secs(300), "FFmpeg penutup").await.with_context(|| format!("gaya penutup {style}"))?;
    Ok(std::path::absolute(out)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Setiap gaya harus lolos dari FFmpeg.
    #[tokio::test]
    async fn styles_render() {
        let t = std::env::temp_dir().join(format!("openklip-penutup-{}", std::process::id()));
        for st in &STYLES {
            let s = Settings { outro_style: st.id.into(), work_dir: t.clone(), ..Default::default() };
            let real = std::env::var("OPENKLIP_UJI_REKAMAN").ok().map(|p| (PathBuf::from(p), Some([0.825, 0.495, 0.175, 0.292])));
            let p = sample(&s, real, 0, &t.join(st.id)).await.unwrap();
            if let Ok(d) = std::env::var("OPENKLIP_UJI_PENUTUP") {
                std::fs::copy(&p, Path::new(&d).join(format!("{}.mp4", st.id))).unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(t);
    }

    #[test]
    fn picks_style() {
        assert_eq!(pick("neon", 5).unwrap().id, "neon");
        assert_eq!(pick(RANDOM, 9).unwrap().id, STYLES[2].id);
        assert!(pick(PLAIN, 0).is_none());
        assert_eq!(balance("Ikuti untuk momen berikutnya"), ["Ikuti untuk", "momen berikutnya"]);
        assert!(balance("  ").is_empty());
    }
}
