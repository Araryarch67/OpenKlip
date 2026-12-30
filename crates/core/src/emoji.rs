//! Emoji berwarna sebagai gambar, diambil dari font emoji sistem (Noto di Linux, Segoe di Windows).
//! Font tidak ikut dibawa; hasilnya disimpan sebagai PNG dan dipakai seperti overlay gambar biasa.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use tiny_skia::*;
use ttf_parser::{Face, GlyphId, RgbaColor, colr};

const SIDE: u32 = 512;

/// Pilihan cepat di panel Sticker.
pub const PICKS: &str = "😂🤣😭😱🤯😍🥰😎🤔🙄😡🥶🤡💀👻👽🤖💩👍👎👏🙏💪👀🧠🔥💥✨⭐⚡💯✅❌❗❓💢💤💔🎉🎮🏆🥇🎯🚀💰💎🎵🔔📌🚨👑🐐";

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    for p in l.flatten().map(|e| e.path()) {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if p.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, out);
            }
        } else if n == "seguiemj.ttf" || (n.contains("emoji") && (n.ends_with(".ttf") || n.ends_with(".otf"))) {
            out.push(p);
        }
    }
}

/// Folder font sistem dan pengguna.
pub(crate) fn font_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = vec![];
    if cfg!(windows) {
        dirs.push(PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts"));
    } else {
        dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts", "/run/host/fonts"].map(PathBuf::from));
    }
    dirs.extend(dirs::font_dir());
    if let Some(d) = dirs::data_local_dir() {
        dirs.push(d.join("Microsoft/Windows/Fonts"));
    }
    dirs
}

fn fonts() -> Vec<PathBuf> {
    let mut out = vec![];
    font_dirs().iter().for_each(|d| walk(d, 3, &mut out));
    out
}

/// Simpan satu emoji sebagai PNG persegi.
pub fn png(text: &str, out: &Path) -> Result<()> {
    let mut c = text.trim().chars().filter(|c| *c != '\u{fe0f}');
    let (Some(ch), None) = (c.next(), c.next()) else { bail!("pakai satu emoji saja; emoji gabungan seperti keluarga atau bendera belum didukung") };
    let l = fonts();
    if l.is_empty() {
        bail!("font emoji belum terpasang di komputer ini");
    }
    for f in l {
        let Ok(data) = std::fs::read(&f) else { continue };
        let Ok(face) = Face::parse(&data, 0) else { continue };
        let Some(g) = face.glyph_index(ch) else { continue };
        if let Some(pm) = raster(&face, g).or_else(|| vector(&face, g)) {
            return pm.save_png(out).context("menyimpan emoji");
        }
    }
    bail!("emoji {ch} tidak ada di font komputer ini")
}

/// Font bergambar titik, misalnya Noto Color Emoji lama.
fn raster(face: &Face, g: GlyphId) -> Option<Pixmap> {
    let r = face.glyph_raster_image(g, u16::MAX).filter(|r| r.format == ttf_parser::RasterImageFormat::PNG)?;
    let src = Pixmap::decode_png(r.data).ok()?;
    let mut pm = Pixmap::new(SIDE, SIDE)?;
    let k = SIDE as f32 / src.width().max(src.height()) as f32;
    let at = |n: u32| (SIDE as f32 - n as f32 * k) / 2.0;
    let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
    pm.draw_pixmap(0, 0, src.as_ref(), &paint, Transform::from_row(k, 0.0, 0.0, k, at(src.width()), at(src.height())), None);
    Some(pm)
}

/// Font vektor berlapis (COLR), misalnya Segoe UI Emoji.
fn vector(face: &Face, g: GlyphId) -> Option<Pixmap> {
    if !face.is_color_glyph(g) {
        return None;
    }
    let (up, down) = (face.ascender() as f32, face.descender() as f32);
    let wide = face.glyph_hor_advance(g).unwrap_or(face.units_per_em()) as f32;
    let k = SIDE as f32 / wide.max(up - down) * 0.98;
    let base = Transform::from_row(k, 0.0, 0.0, -k, (SIDE as f32 - wide * k) / 2.0, (SIDE as f32 + (up + down) * k) / 2.0);
    let mut p = Canvas { face, pm: vec![Pixmap::new(SIDE, SIDE)?], modes: vec![], tf: vec![base], clips: vec![None], path: None };
    face.paint_color_glyph(g, 0, RgbaColor::new(0, 0, 0, 255), &mut p)?;
    p.pm.into_iter().next().filter(|p| p.pixels().iter().any(|x| x.alpha() > 0))
}

struct Canvas<'a, 'f> {
    face: &'a Face<'f>,
    pm: Vec<Pixmap>,
    modes: Vec<BlendMode>,
    tf: Vec<Transform>,
    clips: Vec<Option<Mask>>,
    path: Option<Path2>,
}
type Path2 = tiny_skia::Path;

struct Outline(PathBuilder);

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn color(c: RgbaColor) -> Color {
    Color::from_rgba8(c.red, c.green, c.blue, c.alpha)
}

fn spread(e: colr::GradientExtend) -> SpreadMode {
    match e {
        colr::GradientExtend::Pad => SpreadMode::Pad,
        colr::GradientExtend::Repeat => SpreadMode::Repeat,
        colr::GradientExtend::Reflect => SpreadMode::Reflect,
    }
}

impl Canvas<'_, '_> {
    fn now(&self) -> Transform {
        *self.tf.last().unwrap_or(&Transform::identity())
    }

    fn clip(&mut self, path: Option<Path2>) {
        let mut m = self.clips.last().cloned().flatten();
        if let Some(p) = path {
            let tf = self.now();
            match &mut m {
                Some(m) => m.intersect_path(&p, FillRule::Winding, true, tf),
                None => {
                    m = Mask::new(SIDE, SIDE);
                    if let Some(m) = &mut m {
                        m.fill_path(&p, FillRule::Winding, true, tf);
                    }
                }
            }
        }
        self.clips.push(m);
    }
}

impl<'a> colr::Painter<'a> for Canvas<'_, '_> {
    fn outline_glyph(&mut self, g: GlyphId) {
        let mut b = Outline(PathBuilder::new());
        self.face.outline_glyph(g, &mut b);
        self.path = b.0.finish();
    }

    fn paint(&mut self, p: colr::Paint<'a>) {
        let tf = self.now();
        let shader = match p {
            colr::Paint::Solid(c) => Some(Shader::SolidColor(color(c))),
            colr::Paint::LinearGradient(g) => {
                // Titik ketiga menentukan arah garis warna; ujungnya diproyeksikan supaya tegak lurus.
                let (dx, dy, px, py) = (g.x1 - g.x0, g.y1 - g.y0, g.x2 - g.x0, g.y2 - g.y0);
                let n = px * px + py * py;
                let t = if n > 0.0 { (dx * px + dy * py) / n } else { 0.0 };
                let end = Point::from_xy(g.x1 - t * px, g.y1 - t * py);
                LinearGradient::new(Point::from_xy(g.x0, g.y0), end, g.stops(0, &[]).map(|s| GradientStop::new(s.stop_offset, color(s.color))).collect(), spread(g.extend), tf)
            }
            colr::Paint::RadialGradient(g) => RadialGradient::new(Point::from_xy(g.x0, g.y0), g.r0, Point::from_xy(g.x1, g.y1), g.r1, g.stops(0, &[]).map(|s| GradientStop::new(s.stop_offset, color(s.color))).collect(), spread(g.extend), tf),
            colr::Paint::SweepGradient(g) => g.stops(0, &[]).next().map(|s| Shader::SolidColor(color(s.color))),
        };
        let (Some(shader), Some(pm)) = (shader, self.pm.last_mut()) else { return };
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        let mask = self.clips.last().and_then(|m| m.as_ref());
        // COLR versi 0 mengecat garis luar langsung; versi 1 mengecat lewat klip.
        if let (None, Some(path)) = (mask, &self.path) {
            pm.fill_path(path, &paint, FillRule::Winding, tf, None);
        } else if let Some(r) = Rect::from_xywh(0.0, 0.0, SIDE as f32, SIDE as f32) {
            pm.fill_rect(r, &paint, Transform::identity(), mask);
        }
    }

    fn push_clip(&mut self) {
        let p = self.path.take();
        self.clip(p);
    }

    fn push_clip_box(&mut self, b: colr::ClipBox) {
        let p = Rect::from_ltrb(b.x_min, b.y_min, b.x_max, b.y_max).map(PathBuilder::from_rect);
        self.clip(p);
    }

    fn pop_clip(&mut self) {
        if self.clips.len() > 1 {
            self.clips.pop();
        }
    }

    fn push_layer(&mut self, mode: colr::CompositeMode) {
        use colr::CompositeMode as M;
        if let Some(p) = Pixmap::new(SIDE, SIDE) {
            self.pm.push(p);
            self.modes.push(match mode {
                M::Clear => BlendMode::Clear, M::Source => BlendMode::Source, M::Destination => BlendMode::Destination, M::DestinationOver => BlendMode::DestinationOver,
                M::SourceIn => BlendMode::SourceIn, M::DestinationIn => BlendMode::DestinationIn, M::SourceOut => BlendMode::SourceOut, M::DestinationOut => BlendMode::DestinationOut,
                M::SourceAtop => BlendMode::SourceAtop, M::DestinationAtop => BlendMode::DestinationAtop, M::Xor => BlendMode::Xor, M::Plus => BlendMode::Plus,
                M::Screen => BlendMode::Screen, M::Overlay => BlendMode::Overlay, M::Multiply => BlendMode::Multiply, M::Darken => BlendMode::Darken, M::Lighten => BlendMode::Lighten,
                _ => BlendMode::SourceOver,
            });
        }
    }

    fn pop_layer(&mut self) {
        if let (true, Some(mode)) = (self.pm.len() > 1, self.modes.pop()) && let Some(top) = self.pm.pop() && let Some(pm) = self.pm.last_mut() {
            pm.draw_pixmap(0, 0, top.as_ref(), &PixmapPaint { blend_mode: mode, ..Default::default() }, Transform::identity(), None);
        }
    }

    fn push_transform(&mut self, t: ttf_parser::Transform) {
        let n = self.now().pre_concat(Transform::from_row(t.a, t.b, t.c, t.d, t.e, t.f));
        self.tf.push(n);
    }

    fn pop_transform(&mut self) {
        if self.tf.len() > 1 {
            self.tf.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_every_pick_from_the_system_font() {
        assert!(png("ab", Path::new("x")).is_err() && png("", Path::new("x")).is_err());
        if fonts().is_empty() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        for c in PICKS.chars() {
            let p = d.path().join("e.png");
            png(&c.to_string(), &p).unwrap();
            let i = image::open(&p).unwrap().to_rgba8();
            let seen = i.pixels().filter(|p| p[3] > 200).count();
            assert!(i.width() == SIDE && seen > 9000 && i.get_pixel(0, 0)[3] < 30, "{c} {seen}");
        }
    }
}
