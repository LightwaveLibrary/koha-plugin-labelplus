use std::fmt::Write;
use std::sync::OnceLock;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

/// A filled shape, in points, y down.
#[derive(Clone, Debug, Default)]
pub struct Shape(pub Vec<Seg>);

impl Shape {
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.0.extend([Seg::Move(x, y), Seg::Line(x + w, y), Seg::Line(x + w, y + h), Seg::Line(x, y + h), Seg::Close]);
    }
    pub fn map(&mut self, f: impl Fn(f64, f64) -> (f64, f64)) {
        for s in &mut self.0 {
            *s = match *s {
                Seg::Move(x, y) => { let p = f(x, y); Seg::Move(p.0, p.1) }
                Seg::Line(x, y) => { let p = f(x, y); Seg::Line(p.0, p.1) }
                Seg::Cubic(a, b, c, d, x, y) => {
                    let (p, q, r) = (f(a, b), f(c, d), f(x, y));
                    Seg::Cubic(p.0, p.1, q.0, q.1, r.0, r.1)
                }
                Seg::Close => Seg::Close,
            }
        }
    }
    pub fn svg(&self) -> String {
        let mut o = String::new();
        for s in &self.0 {
            let _ = match *s {
                Seg::Move(x, y) => write!(o, "M{x:.3} {y:.3}"),
                Seg::Line(x, y) => write!(o, "L{x:.3} {y:.3}"),
                Seg::Cubic(a, b, c, d, x, y) => write!(o, "C{a:.3} {b:.3} {c:.3} {d:.3} {x:.3} {y:.3}"),
                Seg::Close => write!(o, "Z"),
            };
        }
        o
    }
}

pub struct Font {
    face: Face<'static>,
    scale: f64,
}

static REGULAR: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
static BOLD: &[u8] = include_bytes!("../fonts/LiberationSans-Bold.ttf");

pub fn font(bold: bool) -> &'static Font {
    static R: OnceLock<Font> = OnceLock::new();
    static B: OnceLock<Font> = OnceLock::new();
    let load = |data| {
        let face = Face::parse(data, 0).expect("bundled font");
        let scale = 1.0 / face.units_per_em() as f64;
        Font { face, scale }
    };
    if bold { B.get_or_init(|| load(BOLD)) } else { R.get_or_init(|| load(REGULAR)) }
}

struct Pen<'a> {
    out: &'a mut Shape,
    x: f64,
    y: f64,
    k: f64,
    at: (f64, f64),
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> (f64, f64) {
        (self.x + x as f64 * self.k, self.y - y as f64 * self.k)
    }
}

impl OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.p(x, y);
        self.out.0.push(Seg::Move(self.at.0, self.at.1));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.at = self.p(x, y);
        self.out.0.push(Seg::Line(self.at.0, self.at.1));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, c, e) = (self.at, self.p(x1, y1), self.p(x, y));
        let t = 2.0 / 3.0;
        self.out.0.push(Seg::Cubic(
            a.0 + t * (c.0 - a.0), a.1 + t * (c.1 - a.1),
            e.0 + t * (c.0 - e.0), e.1 + t * (c.1 - e.1), e.0, e.1,
        ));
        self.at = e;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, e) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.out.0.push(Seg::Cubic(a.0, a.1, b.0, b.1, e.0, e.1));
        self.at = e;
    }
    fn close(&mut self) {
        self.out.0.push(Seg::Close);
    }
}

impl Font {
    fn glyph(&self, c: char) -> GlyphId {
        self.face.glyph_index(c).unwrap_or(GlyphId(0))
    }
    pub fn missing(&self, s: &str) -> bool {
        s.chars().any(|c| !c.is_whitespace() && self.face.glyph_index(c).is_none())
    }
    pub fn width(&self, s: &str, size: f64) -> f64 {
        s.chars().map(|c| self.face.glyph_hor_advance(self.glyph(c)).unwrap_or(0) as f64).sum::<f64>() * self.scale * size
    }
    /// Capital height as a share of the type size.
    pub fn cap(&self) -> f64 {
        self.face.capital_height().unwrap_or(1409) as f64 * self.scale
    }
    pub fn draw(&self, s: &str, size: f64, x: f64, baseline: f64, out: &mut Shape) {
        let k = self.scale * size;
        let mut pen = x;
        for c in s.chars() {
            let g = self.glyph(c);
            self.face.outline_glyph(g, &mut Pen { out, x: pen, y: baseline, k, at: (0.0, 0.0) });
            pen += self.face.glyph_hor_advance(g).unwrap_or(0) as f64 * k;
        }
    }
}

/// Greedy wrap at spaces. A single word wider than `max` keeps its own line.
pub fn wrap(f: &Font, s: &str, size: f64, max: f64) -> Vec<String> {
    let mut lines = vec![];
    for para in s.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && f.width(&next, size) > max {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = next;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// Cuts `s` so that it fits with an ellipsis.
pub fn shorten(f: &Font, s: &str, size: f64, max: f64) -> String {
    let mut t = s.trim_end().to_string();
    while !t.is_empty() && f.width(&format!("{t}…"), size) > max {
        t.pop();
        t.truncate(t.trim_end().len());
    }
    format!("{t}…")
}

/// PS3568.O855 S64 1997 -> PS / 3568 / .O855 / S64 / 1997
pub fn split_lc(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (i, word) in s.split_whitespace().enumerate() {
        if i > 0 {
            out.push(word.into());
            continue;
        }
        let letters = word.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(word.len());
        let (class, rest) = word.split_at(letters);
        if !class.is_empty() {
            out.push(class.into());
        }
        // The cutter starts at the first ".X" where X is a letter.
        let cut = rest.as_bytes().windows(2).position(|w| w[0] == b'.' && w[1].is_ascii_alphabetic());
        let (number, cutter) = rest.split_at(cut.unwrap_or(rest.len()));
        out.extend([number, cutter].iter().filter(|p| !p.is_empty()).map(|p| p.to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lc_breaks_at_class_number_and_cutter() {
        assert_eq!(split_lc("PS3568.O855 S64 1997"), ["PS", "3568", ".O855", "S64", "1997"]);
        assert_eq!(split_lc("QA76.73.R87 K53"), ["QA", "76.73", ".R87", "K53"]);
        assert_eq!(split_lc("813.54 MOR"), ["813.54", "MOR"]);
        assert_eq!(split_lc("FIC"), ["FIC"]);
    }
    #[test]
    fn shortened_text_fits() {
        let f = font(false);
        let s = shorten(f, "One Hundred Years of Solitude", 10.0, 60.0);
        assert!(s.ends_with('…') && f.width(&s, 10.0) <= 60.0);
    }
}
