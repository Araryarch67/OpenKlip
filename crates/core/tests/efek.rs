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
    for l in fx::EQS { all.push((format!("eq-{}", l.0), Fx { eq: l.0.into(), ..Default::default() })) }
    let cube = d.path().join("w.cube");
    std::fs::write(&cube, "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n").unwrap();
    all.push(("mundur-cepat".into(), Fx { reverse: true, speed: 2.0, fade_in: 0.3, fade_out: 0.3, ..Default::default() }));
    all.push(("lambat".into(), Fx { speed: 0.25, denoise: true, voice: true, ..Default::default() }));
    all.push(("bentuk".into(), Fx { crop: [0.1, 0.1, 0.2, 0.0], rotate: 90, flip_h: true, flip_v: true, stabilize: true, ..Default::default() }));
    all.push(("warna".into(), Fx {
        brightness: 0.2, contrast: 0.2, saturation: -0.3, temperature: 1.0, hue: 40.0, sharpen: 0.5, blur: 0.1, grain: 0.4, vignette: 0.6,
        auto_color: true, lut: cube.to_string_lossy().into_owned(), ..Default::default()
    }));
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
