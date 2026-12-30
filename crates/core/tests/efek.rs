//! Render sungguhan untuk semua efek, transisi, lapisan, dan gaya teks. Butuh ffmpeg.
//! `OPENKLIP_LIHAT=/folder` menyalin hasilnya untuk diperiksa dengan mata.

use openklip_core::config::Settings;
use openklip_core::editor::{AudioItem, Doc, Look, Overlay, TextItem, TextStyle, VideoItem};
use openklip_core::fx::{self, AudioFx, Fx, Transition};
use openklip_core::render;
use std::path::Path;
use std::process::Command;

fn ff(args: &[&str]) {
    assert!(Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).status().unwrap().success(), "{args:?}");
}

fn setup(root: &Path) -> (Settings, String) {
    let src = root.join("src.mp4").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=12", "-f", "lavfi", "-i", "sine=f=300:d=12", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-shortest", &src]);
    (Settings { output_dir: root.join("hasil"), work_dir: root.join("kerja"), renderer: "bawaan".into(), ..Default::default() }, src)
}

fn keep(p: &Path, name: &str) {
    if let Ok(d) = std::env::var("OPENKLIP_LIHAT") {
        std::fs::copy(p, Path::new(&d).join(name)).unwrap();
    }
}

#[tokio::test]
async fn every_effect_bakes_to_exact_length() {
    let d = tempfile::tempdir().unwrap();
    let (s, src) = setup(d.path());
    let mut all: Vec<(String, Fx)> = vec![];
    for l in fx::LOOKS { all.push((format!("look-{}", l.0), Fx { look: l.0.into(), ..Default::default() })) }
    for l in fx::EFFECTS { all.push((format!("efek-{}", l.0), Fx { effect: l.0.into(), ..Default::default() })) }
    for l in fx::MOTIONS { all.push((format!("gerak-{}", l.0), Fx { motion: l.0.into(), ..Default::default() })) }
    let cube = d.path().join("w.cube");
    std::fs::write(&cube, "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n").unwrap();
    all.push(("mundur-cepat".into(), Fx { reverse: true, speed: 2.0, fade_in: 0.3, fade_out: 0.3, ..Default::default() }));
    all.push(("lambat".into(), Fx { speed: 0.25, denoise: true, voice: true, ..Default::default() }));
    all.push(("bentuk".into(), Fx { crop: [0.1, 0.1, 0.2, 0.0], rotate: 90, flip_h: true, flip_v: true, stabilize: true, ..Default::default() }));
    all.push(("warna".into(), Fx {
        brightness: 0.2, contrast: 0.2, saturation: -0.3, temperature: 1.0, hue: 40.0, sharpen: 0.5, blur: 0.1, grain: 0.4, vignette: 0.6,
        auto_color: true, lut: cube.to_string_lossy().into_owned(), ..Default::default()
    }));
    for (n, f) in [
        ("glow", Fx { glow: 0.8, ..Default::default() }), ("rgb", Fx { rgb: 0.7, ..Default::default() }), ("shake", Fx { shake: 0.8, ..Default::default() }),
        ("zoomblur", Fx { zoom_blur: 0.8, ..Default::default() }), ("motionblur", Fx { motion_blur: 1.0, ..Default::default() }),
        ("semua", Fx { glow: 0.5, rgb: 0.5, shake: 0.5, zoom_blur: 0.5, motion_blur: 0.5, effect: "leak".into(), effect_amount: 0.5, speed: 2.0, ramp: vec![[0.0, 1.0], [1.0, 3.0]], ..Default::default() }),
    ] {
        all.push((n.into(), f));
    }
    all.push(("dingin".into(), Fx { temperature: -1.0, ..Default::default() }));
    for (name, f) in all {
        let v = VideoItem { inp: 1.0, fx: f.checked().unwrap(), ..VideoItem::new(src.clone(), 1.5, 12.0, Look::Cover, true) };
        let p = fx::bake(&s, &v).await.unwrap_or_else(|e| panic!("{name}: {e:#}"));
        let i = render::probe(&s, &p).await.unwrap();
        assert!((i.duration - 1.5).abs() < 0.08, "{name}: {}", i.duration);
        keep(&p, &format!("{name}.mp4"));
    }
}

#[tokio::test]
async fn every_transition_keeps_timing() {
    let d = tempfile::tempdir().unwrap();
    let (s, src) = setup(d.path());
    for (k, _) in fx::TRANSITIONS {
        let mut doc = Doc { w: 540, h: 960, ..Default::default() };
        let mut a = VideoItem { inp: 1.0, ..VideoItem::new(src.clone(), 1.0, 12.0, Look::Framed, true) };
        a.transition = Some(Transition { kind: (*k).into(), dur: 0.6 }.checked().unwrap());
        doc.push_video(a);
        doc.push_video(VideoItem { inp: 6.0, ..VideoItem::new(src.clone(), 1.0, 12.0, Look::Cover, true) });
        let f = fx::flatten(&s, &doc).await.unwrap_or_else(|e| panic!("{k}: {e:#}"));
        assert_eq!(f.video.len(), 3, "{k}");
        assert!((f.duration() - doc.duration()).abs() < 0.01, "{k}");
        let i = render::probe(&s, Path::new(&f.video[1].src)).await.unwrap();
        assert!((i.duration - 0.6).abs() < 0.07, "{k}: {}", i.duration);
        keep(Path::new(&f.video[1].src), &format!("trans-{k}.mp4"));
    }
}

#[tokio::test]
async fn layered_document_renders() {
    let d = tempfile::tempdir().unwrap();
    let (s, src) = setup(d.path());
    let green = d.path().join("hijau.mp4").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=0x00ff00:s=320x320:r=30:d=6,drawbox=x=100:y=100:w=120:h=120:color=red:t=fill", "-c:v", "libx264", "-pix_fmt", "yuv420p", &green]);
    let mut doc = Doc::default();
    let mut a = VideoItem::new(src.clone(), 3.0, 12.0, Look::Framed, true);
    a.transition = Some(Transition { kind: "slideleft".into(), dur: 0.8 });
    a.fx.look = "hangat".into();
    doc.push_video(a);
    doc.push_video(VideoItem { inp: 5.0, ..VideoItem::new(src.clone(), 3.0, 12.0, Look::Cover, true) });
    let (star, aspect) = fx::shape_png(&s, "bintang", "#ffd60a").unwrap();
    let o = |src: String, x: f64, y: f64, w: f64, aspect: f64| Overlay { src, x, y, w, aspect, start: 0.5, dur: 5.0, ..Default::default() };
    let star = star.to_string_lossy().into_owned();
    doc.overlay = vec![
        Overlay { to: Some([0.8, 0.15, 0.4]), rotation: 20.0, ..o(star.clone(), 0.2, 0.15, 0.2, aspect) },
        Overlay { video: true, src_dur: 12.0, mask: "circle".into(), anim: "slide".into(), has_audio: true, ..o(src.clone(), 0.25, 0.85, 0.35, 16.0 / 9.0) },
        Overlay { video: true, src_dur: 6.0, key: "#00ff00".into(), ..o(green, 0.8, 0.85, 0.3, 1.0) },
        Overlay { opacity: 40.0, anim: "fade".into(), mask: "round".into(), ..o(star, 0.5, 0.5, 0.3, aspect) },
    ];
    let mut music = AudioItem::new(src.clone(), 0.0, 6.0);
    (music.duck, music.fx) = (true, AudioFx { fade_in: 1.0, fade_out: 1.0, ..Default::default() });
    doc.audio.push(music);
    let t = |text: &str, y: f64, style: TextStyle| TextItem { style, ..TextItem::new(text, 0.5, 5.0, 70.0, y) };
    let st = TextStyle::default;
    for x in [
        t("kata demi kata menyala", 0.30, TextStyle { anim: "karaoke".into(), ..st() }),
        t("diketik pelan", 0.38, TextStyle { anim: "type".into(), italic: true, ..st() }),
        t("kotak latar", 0.62, TextStyle { boxed: "#d62828".into(), anim: "slide".into(), fade_out: true, ..st() }),
        t("", 0.70, TextStyle { timer: "down".into(), ..st() }),
        t("miring", 0.76, TextStyle { rotation: -12.0, x: 0.7, ..st() }),
    ] {
        doc.push_text(x);
    }
    let out = d.path().join("lapis.mp4");
    render::render_doc(&s, &doc, None, &out, &d.path().join("k")).await.unwrap();
    let i = render::probe(&s, &out).await.unwrap();
    assert_eq!((i.width, i.height), (1080, 1920));
    assert!((i.duration - 6.0).abs() < 0.1, "{}", i.duration);
    keep(&out, "lapis.mp4");
}

#[tokio::test]
async fn finds_scenes_and_silence() {
    let d = tempfile::tempdir().unwrap();
    let (s, _) = setup(d.path());
    let p = d.path().join("j.mp4").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=red:s=320x180:r=30:d=3", "-f", "lavfi", "-i", "testsrc=s=320x180:r=30:d=3", "-f", "lavfi", "-i", "sine=f=400:d=6",
        "-filter_complex", "[0][1]concat=n=2:v=1:a=0,format=yuv420p[v];[2]volume=0:enable='between(t,2,4)'[a]", "-map", "[v]", "-map", "[a]", &p]);
    let c = fx::scenes(&s, &p, 0.0, 6.0).await.unwrap();
    assert!(c.iter().any(|t| (t - 3.0).abs() < 0.1), "{c:?}");
    let g = fx::silences(&s, &p, 0.0, 6.0, 0.6).await.unwrap();
    assert!(g.len() == 1 && (g[0].0 - 2.12).abs() < 0.1 && (g[0].1 - 3.88).abs() < 0.1, "{g:?}");
}

fn pixel(p: &Path, t: f64, x: u32, y: u32) -> [u8; 3] {
    pixel_as(p, t, x, y, "")
}

/// `matrix` memaksa cara membaca warnanya; FFmpeg 6 memakai bt601 walaupun videonya bertanda bt709.
fn pixel_as(p: &Path, t: f64, x: u32, y: u32, matrix: &str) -> [u8; 3] {
    let o = Command::new("ffmpeg").args(["-v", "error", "-ss", &t.to_string(), "-i"]).arg(p)
        .args(["-frames:v", "1", "-vf", &format!("crop=2:2:{x}:{y},scale=1:1{matrix}"), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().unwrap();
    o.stdout[..3].try_into().unwrap()
}

/// Lapisan dan klip utama harus tepat di titik keyframe-nya, dan topeng memotong di tempat yang benar.
#[tokio::test]
async fn keyframes_and_masks_render_in_place() {
    use openklip_core::motion::{Cut, Key, Pose};
    let d = tempfile::tempdir().unwrap();
    let (s, _) = setup(d.path());
    let mk = |c: &str| {
        let p = d.path().join(format!("{c}.mp4")).to_string_lossy().into_owned();
        ff(&["-f", "lavfi", "-i", &format!("color={c}:s=540x960:r=30:d=4"), "-f", "lavfi", "-i", "sine=f=300:d=4", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", &p]);
        p
    };
    let k = |t: f64, x: f64, y: f64, s: f64, r: f64, o: f64, e: &str| Key { t, pose: Pose { x, y, s, r, o }, ease: e.into(), bend: [0.0; 2] };
    let mut doc = Doc { w: 540, h: 960, ..Default::default() };
    // Klip hijau setengah ukuran, dari kiri atas ke kanan bawah, bertopeng lingkaran.
    let mut v = VideoItem::new(mk("lime"), 4.0, 4.0, Look::Cover, true);
    v.keys = vec![k(0.0, 0.25, 0.25, 0.5, 0.0, 100.0, "halus"), k(1.0, 0.25, 0.25, 0.5, 0.0, 100.0, ""), k(3.0, 0.75, 0.75, 0.5, 90.0, 100.0, "")];
    v.cut = Some(Cut { shape: "bulat".into(), w: 1.0, h: 1.0, ..Default::default() });
    doc.push_video(v);
    let red = d.path().join("red.png").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=red:s=200x200", "-frames:v", "1", &red]);
    doc.overlay = vec![Overlay {
        id: 9, src: red, start: 0.5, dur: 3.0, aspect: 1.0, cut: Some(Cut { shape: "belah".into(), ..Default::default() }),
        keys: vec![k(0.0, 0.8, 0.1, 0.2, 0.0, 100.0, "diam"), k(1.0, 0.2, 0.9, 0.4, 0.0, 100.0, ""), k(2.5, 0.2, 0.9, 0.4, 0.0, 0.0, "")], ..Default::default()
    }];
    let out = d.path().join("gerak.mp4");
    render::render_doc(&s, &doc, None, &out, &d.path().join("k")).await.unwrap();
    keep(&out, "gerak.mp4");
    let is = |t: f64, x: u32, y: u32, c: &str| {
        let p = pixel(&out, t, x, y);
        let got = if p[0] > 150 && p[1] < 90 { "merah" } else if p[1] > 150 && p[0] < 90 { "hijau" } else if p.iter().all(|v| *v < 40) { "hitam" } else { "lain" };
        assert_eq!(got, c, "t={t} x={x} y={y} {p:?}");
    };
    is(0.5, 135, 240, "hijau");
    is(0.5, 5, 5, "hitam");
    is(0.5, 405, 720, "hitam");
    is(3.3, 405, 720, "hijau");
    is(3.3, 135, 240, "hitam");
    // Berputar 90°: lingkaran lonjong kini lebar, bukan tinggi.
    is(3.3, 405, 560, "hitam");
    is(1.0, 432, 80, "merah");
    is(1.0, 432, 120, "hitam");
    is(1.6, 108, 830, "merah");
    is(1.6, 108, 900, "hitam");
    let p = pixel(&out, 2.25, 108, 830);
    assert!((100..160).contains(&p[0]), "setengah pudar: {p:?}");
}

/// Dokumen berpuluh potongan disatukan bertahap; urutan dan waktunya tidak boleh bergeser.
#[tokio::test]
async fn many_cuts_keep_order_and_timing() {
    let t = tempfile::tempdir().unwrap();
    let (s, _) = setup(t.path());
    let mut src = vec![];
    for (n, c) in ["red", "blue", "lime"].iter().enumerate() {
        let p = t.path().join(format!("{c}.mp4")).to_string_lossy().into_owned();
        ff(&["-f", "lavfi", "-i", &format!("color={c}:s=320x180:r=30:d=2"), "-f", "lavfi", "-i", &format!("sine=frequency={}:d=2", 300 + 200 * n), "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", &p]);
        src.push(p);
    }
    let mut d = Doc { w: 320, h: 180, ..Default::default() };
    for i in 0..41 {
        d.push_video(VideoItem::new(src[i % 3].clone(), 0.5, 2.0, Look::Cover, true));
    }
    let out = t.path().join("hasil.mp4");
    let (info, _) = render::render_doc(&s, &d, None, &out, &t.path().join("kerja")).await.unwrap();
    assert!((info.duration - 20.5).abs() < 0.06, "{}", info.duration);
    for i in [0usize, 15, 16, 17, 31, 32, 40] {
        // Persis di dekat kedua tepi potongan.
        for at in [0.04, 0.44] {
            let p = pixel(&out, i as f64 * 0.5 + at, 160, 90);
            let main = (0..3).max_by_key(|k| p[*k]).unwrap();
            assert_eq!(main, [0, 2, 1][i % 3], "potongan {i} detik {at}: {p:?}");
        }
    }
}

/// Kekuatan satu nada di rentang waktu tertentu, dalam dB.
fn tone(p: &Path, t: f64, dur: f64, hz: u32) -> f64 {
    let o = Command::new("ffmpeg").args(["-hide_banner", "-nostdin", "-ss", &t.to_string(), "-t", &dur.to_string(), "-i"]).arg(p)
        .args(["-vn", "-af", &format!("bandpass=f={hz}:width_type=h:w=30,bandpass=f={hz}:width_type=h:w=30,volumedetect"), "-f", "null", "-"]).output().unwrap();
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    e.split("mean_volume: ").nth(1).and_then(|x| x.split(' ').next()).and_then(|x| x.parse().ok()).unwrap_or(-99.0)
}

/// Tahap 1 dari ujung ke ujung: roll, potong J, trek tersembunyi dan bisu, potong serta balik lapisan.
#[tokio::test]
async fn stage_one_edits_reach_the_render() {
    let t = tempfile::tempdir().unwrap();
    let (s, _) = setup(t.path());
    let mk = |c: &str, hz: u32| {
        let p = t.path().join(format!("{c}.mp4")).to_string_lossy().into_owned();
        ff(&["-f", "lavfi", "-i", &format!("color={c}:s=320x180:r=30:d=6"), "-f", "lavfi", "-i", &format!("sine=frequency={hz}:d=6"), "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", &p]);
        p
    };
    let mut d = Doc { w: 320, h: 180, ..Default::default() };
    let a = d.push_video(VideoItem { inp: 1.0, ..VideoItem::new(mk("red", 400), 2.0, 6.0, Look::Cover, true) });
    d.push_video(VideoItem { inp: 2.0, ..VideoItem::new(mk("blue", 1500), 2.0, 6.0, Look::Cover, true) });
    d.roll(a, 0.5).unwrap();
    d.split_edit(a, -1.0).unwrap();
    // Gambar kiri kuning, kanan hijau; yang tersisa hanya setengah kanan, lalu dibalik.
    let two = t.path().join("dua.png").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=yellow:s=100x100", "-f", "lavfi", "-i", "color=lime:s=50x100", "-f", "lavfi", "-i", "color=white:s=50x100", "-filter_complex", "[0][1]overlay=100:0[x];[x]pad=200:100[y];[y][1]overlay=100:0[z];[z][2]overlay=150:0", "-frames:v", "1", &two]);
    d.overlay = vec![Overlay { id: 70, src: two, start: 0.0, dur: 4.0, aspect: 2.0, crop: [0.5, 0.0, 0.0, 0.0], flip_h: true, w: 0.25, x: 0.5, y: 0.5, ..Default::default() }];
    let out = t.path().join("tahap1.mp4");
    let (info, _) = render::render_doc(&s, &d, None, &out, &t.path().join("k1")).await.unwrap();
    keep(&out, "tahap1.mp4");
    assert!((info.duration - 4.0).abs() < 0.06);
    let main = |p: [u8; 3]| (0..3).max_by_key(|k| p[*k]).unwrap();
    // Sambungan gambar bergeser ke 2,5 detik.
    assert_eq!((main(pixel(&out, 2.4, 20, 20)), main(pixel(&out, 2.6, 20, 20))), (0, 2));
    // Suara klip kedua sudah masuk di 1,5 detik.
    for (at, on, off) in [(0.6, 400, 1500), (1.7, 1500, 400), (3.0, 1500, 400)] {
        let (x, y) = (tone(&out, at, 0.6, on), tone(&out, at, 0.6, off));
        assert!(x > y + 25.0, "t={at}: {on} Hz {x} dB, {off} Hz {y} dB");
    }
    // Setengah kanan (hijau, putih) dibalik menjadi putih, hijau; kotaknya 80×80 di tengah.
    let (l, r) = (pixel(&out, 1.0, 130, 90), pixel(&out, 1.0, 185, 90));
    assert!(l.iter().all(|v| *v > 200) && r[1] > 180 && r[0] < 90, "{l:?} {r:?}");
    assert_eq!(main(pixel(&out, 1.0, 110, 90)), 0);

    d.tracks.video.hide = true;
    d.tracks.overlay.hide = true;
    let out = t.path().join("sembunyi.mp4");
    let (info, _) = render::render_doc(&s, &d, None, &out, &t.path().join("k2")).await.unwrap();
    assert!((info.duration - 4.0).abs() < 0.06 && pixel(&out, 1.0, 160, 90).iter().all(|v| *v < 30));
    assert!(tone(&out, 0.6, 0.6, 400) > -40.0);
    d.tracks.audio.mute = true;
    let out = t.path().join("bisu.mp4");
    render::render_doc(&s, &d, None, &out, &t.path().join("k3")).await.unwrap();
    assert!(tone(&out, 0.6, 0.6, 400) < -60.0);
}

fn center(p: &Path, t: f64, w: u32, h: u32, hit: impl Fn([u8; 3]) -> bool) -> (f64, f64, usize) {
    let out = Command::new("ffmpeg").args(["-v", "error", "-ss", &format!("{t:.4}"), "-i"]).arg(p).args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().unwrap().stdout;
    assert_eq!(out.len(), (w * h * 3) as usize, "t={t}");
    let (mut x, mut y, mut n) = (0.0, 0.0, 0usize);
    for (i, c) in out.chunks(3).enumerate() {
        if hit([c[0], c[1], c[2]]) {
            (x, y, n) = (x + (i as u32 % w) as f64, y + (i as u32 / w) as f64, n + 1);
        }
    }
    (x / n.max(1) as f64 / w as f64, y / n.max(1) as f64 / h as f64, n)
}

/// Terang gambar sumber naik lurus terhadap waktu, jadi terang hasil menunjukkan detik sumber yang tampil.
#[tokio::test]
async fn speed_ramps_show_the_right_moment_even_after_a_split() {
    let d = tempfile::tempdir().unwrap();
    let (s, _) = setup(d.path());
    let src = d.path().join("naik.mp4").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=black:s=64x64:r=30:d=10,format=gray,geq=lum='20+21*T'", "-f", "lavfi", "-i", "sine=f=300:d=10", "-c:v", "libx264", "-qp", "4", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", &src]);
    let light = |p: &Path, t: f64| pixel(p, t, 32, 32)[0] as f64;
    // Pemetaan rentang warna diukur dari berkasnya sendiri supaya tidak bergantung pada konversi.
    let (l1, l9) = (light(Path::new(&src), 1.0), light(Path::new(&src), 9.0));
    let at = |l: f64| 1.0 + (l - l1) / (l9 - l1) * 8.0;
    for (id, _, points) in fx::RAMPS {
        for reverse in [false, true] {
            let f = Fx { ramp: points.to_vec(), speed: 2.0, reverse, ..Default::default() }.checked().unwrap();
            let mut doc = Doc { w: 240, h: 240, ..Default::default() };
            doc.push_video(VideoItem { inp: 1.0, fx: f, ..VideoItem::new(src.clone(), 4.0, 10.0, Look::Cover, true) });
            let whole = doc.video[0].clone();
            doc.split(whole.id, 1.5).unwrap();
            assert_eq!(doc.video.len(), 2);
            for i in 1..40 {
                let t = i as f64 * 0.1;
                let v = doc.video.iter().rfind(|v| v.start <= t).unwrap();
                assert!((v.source_at(t - v.start) - whole.source_at(t)).abs() < 0.03, "{id} belah {t}");
            }
            for v in &doc.video {
                let p = fx::bake(&s, v).await.unwrap_or_else(|e| panic!("{id}: {e:#}"));
                let i = render::probe(&s, &p).await.unwrap();
                assert!((i.duration - v.dur).abs() < 0.08 && i.audio_codec.is_some(), "{id}: {} {}", i.duration, v.dur);
                for k in 1..5 {
                    let t = v.dur * k as f64 / 5.0;
                    let (got, want) = (at(light(&p, t)), v.source_at(t));
                    assert!((got - want).abs() < 0.32, "{id} mundur={reverse} t={t}: {got} harusnya {want}");
                }
            }
        }
    }
}

#[tokio::test]
async fn curves_paths_and_animations_render_in_place() {
    use openklip_core::motion::{self, Anims, Key, Pose};
    let d = tempfile::tempdir().unwrap();
    let (s, _) = setup(d.path());
    let red = d.path().join("red.png").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=red:s=100x100", "-frames:v", "1", &red]);
    let is_red = |c: [u8; 3]| c[0] > 140 && c[1] < 90 && c[2] < 90;
    let k = |t: f64, x: f64, y: f64, ease: &str, bend: [f64; 2]| Key { t, pose: Pose { x, y, s: 0.1, r: 0.0, o: 100.0 }, ease: ease.into(), bend };
    let mut doc = Doc { w: 400, h: 400, ..Default::default() };
    doc.push_video(VideoItem::new(String::new(), 4.0, 4.0, Look::Cover, false));
    let keys = vec![k(0.0, 0.1, 0.8, "b:0.42,0,0.58,1", [0.0, -0.4]), k(2.0, 0.6, 0.8, "b:0.34,1.56,0.64,1", [0.0; 2]), k(3.0, 0.8, 0.3, "", [0.0; 2])];
    doc.overlay = vec![Overlay { id: 9, src: red.clone(), dur: 4.0, aspect: 1.0, keys: keys.clone(), ..Default::default() }];
    let out = d.path().join("jalur.mp4");
    render::render_doc(&s, &doc, None, &out, &d.path().join("k")).await.unwrap();
    keep(&out, "jalur.mp4");
    for i in 0..19 {
        let t = i as f64 * 0.2;
        let (x, y, n) = center(&out, t, 400, 400, is_red);
        let p = motion::at(&keys, t).unwrap();
        assert!(n > 900 && (x - p.x).abs() < 0.012 && (y - p.y).abs() < 0.012, "t={t}: {x} {y} harusnya {p:?}");
    }
    // Overlay dan klip utama: masuk dari kiri, lalu keluar dengan mengecil sampai habis.
    let a = Anims { enter: "kiri".into(), exit: "pop".into(), enter_dur: 1.0, exit_dur: 1.0, ..Default::default() };
    doc.overlay = vec![Overlay { id: 9, src: red, dur: 4.0, aspect: 1.0, x: 0.5, y: 0.5, w: 0.2, anims: a.clone(), ..Default::default() }];
    let out = d.path().join("anim.mp4");
    render::render_doc(&s, &doc, None, &out, &d.path().join("k2")).await.unwrap();
    let at = |t: f64| center(&out, t, 400, 400, is_red);
    // Setengah jalan: simpangan 1,2 × 0,5³ = 0,15.
    let (half, mid, late) = (at(0.5), at(2.0), at(3.7));
    assert!((half.0 - 0.35).abs() < 0.015 && (mid.0 - 0.5).abs() < 0.01 && (mid.2 as f64 - 6400.0).abs() < 500.0, "{half:?} {mid:?}");
    assert!(late.2 < mid.2 && at(3.95).2 < 700, "{late:?}");
    for l in motion::EDGE_ANIMS {
        for m in motion::LOOP_ANIMS {
            let mut v = VideoItem { anims: Anims { enter: l.0.into(), exit: l.0.into(), looped: m.0.into(), ..Default::default() }, ..VideoItem::new(d.path().join("src.mp4").to_string_lossy().into_owned(), 1.2, 12.0, Look::Cover, true) };
            v.id = 1;
            if l.0 != "fade" && m.0 != "goyang" {
                continue;
            }
            let mut doc = Doc { w: 200, h: 200, ..Default::default() };
            doc.push_video(v);
            fx::flatten(&s, &doc).await.unwrap_or_else(|e| panic!("{} {}: {e:#}", l.0, m.0));
        }
    }
}

#[tokio::test]
async fn blend_modes_match_their_formula_and_gifs_loop() {
    let d = tempfile::tempdir().unwrap();
    let (s, _) = setup(d.path());
    let base = d.path().join("dasar.mp4").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=0x5078c8:s=200x200:r=30:d=1", "-c:v", "libx264", "-qp", "2", "-pix_fmt", "yuv420p", &base]);
    let top = d.path().join("atas.png").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=0xc86428:s=100x100", "-frames:v", "1", &top]);
    let (a, b) = ([80.0, 120.0, 200.0], [200.0, 100.0, 40.0]);
    for (id, _) in fx::BLENDS {
        let mut doc = Doc { w: 240, h: 240, ..Default::default() };
        doc.push_video(VideoItem::new(base.clone(), 1.0, 1.0, Look::Cover, false));
        doc.overlay = vec![Overlay { id: 9, src: top.clone(), dur: 1.0, aspect: 1.0, x: 0.5, y: 0.5, w: 0.5, opacity: 50.0, blend: (*id).into(), ..Default::default() }];
        let out = d.path().join(format!("{id}.mp4"));
        render::render_doc(&s, &doc, None, &out, &d.path().join("k")).await.unwrap_or_else(|e| panic!("{id}: {e:#}"));
        let (mid, edge) = (pixel(&out, 0.5, 120, 120), pixel(&out, 0.5, 20, 20));
        for i in 0..3 {
            let (x, y): (f64, f64) = (a[i] / 255.0, b[i] / 255.0);
            let hard = |k: f64| if k < 0.5 { 2.0 * x * y } else { 1.0 - 2.0 * (1.0 - x) * (1.0 - y) };
            let f = match *id {
                "screen" => 1.0 - (1.0 - x) * (1.0 - y), "multiply" => x * y, "overlay" => hard(x), "addition" => (x + y).min(1.0), "lighten" => x.max(y), "darken" => x.min(y),
                "hardlight" => hard(y), _ => (x - y).abs(),
            };
            let want = 255.0 * (x + (f - x) * 0.5);
            assert!((mid[i] as f64 - want).abs() < 9.0, "{id} {i}: {mid:?} harusnya {want}");
            assert!((edge[i] as f64 - a[i]).abs() < 8.0, "{id} tepi: {edge:?}");
        }
    }
    // GIF dua warna, setengah detik masing-masing, diputar ulang terus.
    let gif = d.path().join("g.gif").to_string_lossy().into_owned();
    ff(&["-f", "lavfi", "-i", "color=red:s=60x60:r=10:d=0.5", "-f", "lavfi", "-i", "color=lime:s=60x60:r=10:d=0.5", "-filter_complex", "[0][1]concat=n=2", &gif]);
    let q = fx::even_gif(&s, Path::new(&gif)).await.unwrap();
    let mut doc = Doc { w: 240, h: 240, ..Default::default() };
    doc.push_video(VideoItem::new(String::new(), 4.0, 4.0, Look::Cover, false));
    doc.overlay = vec![Overlay { id: 9, src: q.to_string_lossy().into_owned(), gif: true, start: 0.5, dur: 3.0, aspect: 1.0, x: 0.5, y: 0.5, w: 0.5, ..Default::default() }];
    let out = d.path().join("gif.mp4");
    render::render_doc(&s, &doc, None, &out, &d.path().join("k")).await.unwrap();
    for (t, red) in [(0.7, true), (1.2, false), (1.7, true), (2.2, false), (3.2, false)] {
        let p = pixel(&out, t, 120, 120);
        assert_eq!(p[0] > p[1], red, "t={t} {p:?}");
    }
    assert!(pixel(&out, 3.8, 120, 120).iter().all(|c| *c < 30));
}

/// Kerasnya (dB) tiap kanal di satu rentang waktu.
fn loud(p: &Path, from: f64, dur: f64, extra: &str) -> (f64, f64) {
    let one = |c: usize| {
        let o = Command::new("ffmpeg").args(["-hide_banner", "-ss", &from.to_string(), "-t", &dur.to_string(), "-i"]).arg(p)
            .args(["-vn", "-af", &format!("pan=mono|c0=c{c}{extra},volumedetect"), "-f", "null", "-"]).output().unwrap();
        let t = String::from_utf8_lossy(&o.stderr).into_owned();
        t.split("mean_volume: ").nth(1).unwrap_or_else(|| panic!("{t}")).split(' ').next().unwrap().parse().unwrap()
    };
    (one(0), one(1))
}

fn sounds() -> Vec<(String, openklip_core::sound::Sound)> {
    use openklip_core::sound::{CHARACTERS, Sound};
    let d = Sound::default;
    let mut l: Vec<(String, Sound)> = CHARACTERS.iter().map(|c| (format!("suara-{}", c.0), Sound { character: c.0.into(), ..d() })).collect();
    for (n, s) in [
        ("pan", Sound { pan: 1.0, ..d() }), ("eq", Sound { bands: [6.0, -6.0, 3.0, -3.0, 6.0, -12.0], ..d() }), ("gate", Sound { gate: 0.5, ..d() }), ("comp", Sound { comp: 1.0, ..d() }),
        ("deess", Sound { deess: 0.8, ..d() }), ("dereverb", Sound { dereverb: 1.0, ..d() }), ("reverb", Sound { reverb: 1.0, ..d() }), ("delay", Sound { delay: 1.0, ..d() }),
        ("limiter", Sound { limiter: true, ..d() }), ("naik", Sound { pitch: 12.0, ..d() }), ("turun", Sound { pitch: -12.0, ..d() }), ("lufs", Sound { lufs: -16.0, ..d() }),
        ("vokal", Sound { stem: "vokal".into(), ..d() }), ("musik", Sound { stem: "musik".into(), ..d() }), ("kurva", Sound { curve: vec![[-1.0, 0.0], [1.0, -30.0], [2.0, 0.0]], ..d() }),
    ] {
        l.push((n.into(), s));
    }
    l
}

#[tokio::test]
async fn every_sound_effect_mixes_to_exact_length() {
    let d = tempfile::tempdir().unwrap();
    let (s, src) = setup(d.path());
    let eqs = fx::EQS.iter().map(|e| (format!("eq-{}", e.0), AudioFx { eq: e.0.into(), denoise: true, voice: true, ..Default::default() }));
    for (name, x) in sounds().into_iter().map(|(n, x)| (n, AudioFx { sound: x, ..Default::default() })).chain(eqs) {
        let mut doc = Doc { loudness: "asli".into(), ..Default::default() };
        doc.audio.push(AudioItem { id: 1, inp: 1.0, fx: x.checked().unwrap(), ..AudioItem::new(src.clone(), 0.0, 3.0) });
        let p = openklip_core::sound::mix(&s, &doc).await.unwrap_or_else(|e| panic!("{name}: {e:#}"));
        let t = render::audio_duration(&s, &p).await.unwrap();
        assert!((t - 3.0).abs() < 0.01, "{name}: {t}");
        // Sinusnya mono, jadi memang tidak ada isi samping untuk "musik"; gema juga tidak boleh membuatnya diam.
        if name != "musik" {
            assert!(loud(&p, 0.2, 2.6, "").1 > -50.0, "{name} diam");
        }
        keep(&p, &format!("audio-{name}.flac"));
    }
}

#[tokio::test]
async fn mix_follows_pan_pitch_volume_tracks_and_speed() {
    use openklip_core::sound::{self, Sound};
    let d = tempfile::tempdir().unwrap();
    let (s, src) = setup(d.path());
    let base = |x: Sound| {
        let mut doc = Doc { loudness: "asli".into(), ..Default::default() };
        doc.audio.push(AudioItem { id: 1, fx: AudioFx { sound: x, ..Default::default() }, ..AudioItem::new(src.clone(), 0.0, 4.0) });
        doc
    };
    let plain = sound::mix(&s, &base(Sound::default())).await.unwrap();
    let p0 = loud(&plain, 0.5, 3.0, "");
    let right = sound::mix(&s, &base(Sound { pan: 1.0, ..Default::default() })).await.unwrap();
    let (l, r) = loud(&right, 0.5, 3.0, "");
    assert!(l < -80.0 && (r - p0.1).abs() < 1.0, "pan {l} {r}");
    let c = sound::mix(&s, &base(Sound { curve: vec![[1.0, 0.0], [2.0, -20.0]], ..Default::default() })).await.unwrap();
    let (a, b) = (loud(&c, 0.2, 0.6, "").0, loud(&c, 2.5, 1.0, "").0);
    assert!((a - b - 20.0).abs() < 1.0, "kurva {a} {b}");
    // Satu oktaf naik: nadanya pindah dari 300 Hz ke 600 Hz.
    let up = sound::mix(&s, &base(Sound { pitch: 12.0, ..Default::default() })).await.unwrap();
    let (low, high) = (loud(&up, 0.5, 3.0, ",bandpass=f=300:w=40").0, loud(&up, 0.5, 3.0, ",bandpass=f=600:w=40").0);
    assert!(high > low + 10.0, "nada {low} {high}");
    let mut t = base(Sound::default());
    t.tracks.audio.gain_db = -12.0;
    let q = sound::mix(&s, &t).await.unwrap();
    assert!((p0.0 - loud(&q, 0.5, 3.0, "").0 - 12.0).abs() < 0.5);
    t.push_video(VideoItem { muted: true, ..VideoItem::new(src.clone(), 4.0, 12.0, Look::Cover, true) });
    t.tracks.audio.mute = true;
    assert!(loud(&sound::mix(&s, &t).await.unwrap(), 0.5, 3.0, "").0 < -80.0);
    // Klip video cepat, mundur, dan ramp tetap tepat panjangnya.
    let mut v = Doc::default();
    for f in [Fx { speed: 2.0, ..Default::default() }, Fx { reverse: true, ..Default::default() }, Fx { ramp: vec![[0.0, 1.0], [1.0, 3.0]], speed: 2.0, ..Default::default() }] {
        v.push_video(VideoItem { inp: 1.0, fx: f, transition: Some(Transition { kind: "fade".into(), dur: 0.5 }), ..VideoItem::new(src.clone(), 2.0, 12.0, Look::Cover, true) });
    }
    let m = sound::mix(&s, &v).await.unwrap();
    assert!((render::audio_duration(&s, &m).await.unwrap() - 6.0).abs() < 0.01);
    for at in [0.3, 1.9, 2.5, 3.9, 5.0] {
        assert!(loud(&m, at, 0.2, "").0 > -40.0, "hilang di {at}");
    }
    // Hasil ekspor berisi campuran yang sama dengan pratinjau.
    let out = d.path().join("x.mp4");
    render::render_doc(&s, &v, None, &out, &d.path().join("r")).await.unwrap();
    assert!((loud(&out, 1.0, 4.0, "").0 - loud(&m, 1.0, 4.0, "").0).abs() < 0.7);
}

/// Warna di video hasil sama dengan tabel yang dipakai pratinjau, dan adjustment layer hanya bekerja di waktu serta areanya.
#[tokio::test]
async fn grading_matches_the_preview_table_and_stays_in_place() {
    use openklip_core::grade::{Grade, Second};
    use openklip_core::motion::Cut;
    let pixel = |p: &Path, t: f64, x: u32, y: u32| pixel_as(p, t, x, y, ":in_color_matrix=bt709");
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = setup(dir.path());
    let src = dir.path().join("warna.mp4").to_string_lossy().into_owned();
    // Empat bidang: merah, hijau, biru, dan abu-abu.
    ff(&["-f", "lavfi", "-i", "color=0xc04030:s=540x960:r=30:d=3", "-f", "lavfi", "-i", "color=0x30a050:s=540x960:r=30:d=3", "-f", "lavfi", "-i", "color=0x3050c0:s=540x960:r=30:d=3", "-f", "lavfi", "-i", "color=0x808080:s=540x960:r=30:d=3",
        "-filter_complex", "[0][1]hstack[a];[2][3]hstack[b];[a][b]vstack,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-crf", "8", "-colorspace", "bt709", &src]);
    let spots = [(270, 480), (810, 480), (270, 1440), (810, 1440)];
    let clip = |g: Grade| { let mut v = VideoItem::new(src.clone(), 3.0, 3.0, Look::Cover, false); v.fx.grade = g.checked().unwrap(); v };
    let near = |a: [u8; 3], b: [f64; 3], e: f64| a.iter().zip(b).all(|(x, y)| (*x as f64 - y * 255.0).abs() <= e);
    let f = |p: [u8; 3]| p.map(|x| x as f64 / 255.0);
    let out = |n: &str| dir.path().join(n);

    let mut d = Doc::default();
    d.push_video(clip(Grade::default()));
    render::render_doc(&s, &d, None, &out("polos.mp4"), &dir.path().join("k")).await.unwrap();
    let raw = spots.map(|(x, y)| pixel(&out("polos.mp4"), 1.0, x, y));

    let mut hsl = [[0.0; 3]; 8];
    hsl[5] = [0.3, -0.5, 0.2];
    let area = Cut { shape: "kotak".into(), x: 0.25, y: 0.25, w: 0.5, h: 0.5, ..Default::default() };
    let looks = [
        Grade { highlights: -0.4, shadows: 0.6, tint: 0.3, vibrance: 0.4, ..Default::default() },
        Grade { curve: vec![[0.0, 0.05], [0.4, 0.3], [1.0, 0.95]], curve_r: vec![[0.0, 0.0], [0.5, 0.62], [1.0, 1.0]], hsl, ..Default::default() },
        Grade { lift: [0.1, 0.0, -0.1, 0.05], gamma: [0.0, 0.1, 0.0, 0.2], gain: [0.2, 0.0, -0.2, 0.0], strength: 0.7, ..Default::default() },
        Grade { second: vec![Second { hue: 130.0, shift: 60.0, ..Default::default() }, Second { by_color: false, area: Some(area.clone()), saturation: -1.0, ..Default::default() }], ..Default::default() },
    ];
    for (i, g) in looks.into_iter().enumerate() {
        let mut d = Doc::default();
        d.push_video(clip(g.clone()));
        let o = out(&format!("warna{i}.mp4"));
        render::render_doc(&s, &d, None, &o, &dir.path().join("k")).await.unwrap();
        keep(&o, &format!("warna{i}.mp4"));
        for ((x, y), r) in spots.iter().zip(raw) {
            let want = g.at(f(r), (*x as f64 / 1080.0, *y as f64 / 1920.0), (1080.0, 1920.0));
            let got = pixel(&o, 1.0, *x, *y);
            assert!(near(got, want, 7.0), "tampilan {i} di {x},{y}: {got:?}, seharusnya {:?}", want.map(|v| v * 255.0));
        }
        // Tabel gambar untuk shader berisi warna yang sama.
        let lut = image::open(g.strip(&s).unwrap()).unwrap().to_rgb8();
        let c = g.apply([0.5, 0.25, 0.75]);
        assert!(near(lut.get_pixel(16 + 24 * 33, 8).0, c, 1.0));
    }

    let mut d = Doc::default();
    d.push_video(clip(Grade::default()));
    let gray = Grade { second: vec![Second { by_color: false, saturation: -1.0, ..Default::default() }], ..Default::default() };
    d.overlay.push(Overlay { id: 90, adjust: true, start: 1.0, dur: 1.0, w: 1.0, cut: Some(area), grade: gray, ..Default::default() });
    render::render_doc(&s, &d, None, &out("lapisan.mp4"), &dir.path().join("k")).await.unwrap();
    keep(&out("lapisan.mp4"), "lapisan-warna.mp4");
    let flat = |p: [u8; 3]| p.iter().max().unwrap() - p.iter().min().unwrap() < 12;
    assert!(flat(pixel(&out("lapisan.mp4"), 1.5, 270, 480)));
    for (t, x, y, r) in [(0.5, 270, 480, raw[0]), (2.5, 270, 480, raw[0]), (1.5, 810, 480, raw[1]), (1.5, 270, 1440, raw[2])] {
        let p = pixel(&out("lapisan.mp4"), t, x, y);
        assert!(near(p, f(r), 6.0), "{t} {x},{y}: {p:?} {r:?}");
    }
    d.overlay[0].opacity = 50.0;
    render::render_doc(&s, &d, None, &out("separuh.mp4"), &dir.path().join("k")).await.unwrap();
    let (p, full) = (pixel(&out("separuh.mp4"), 1.5, 270, 480), pixel(&out("lapisan.mp4"), 1.5, 270, 480));
    assert!(near(p, std::array::from_fn(|i| (full[i] as f64 + raw[0][i] as f64) / 510.0), 7.0), "{p:?}");
}
