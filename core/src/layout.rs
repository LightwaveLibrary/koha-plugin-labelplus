use crate::barcode;
use crate::model::*;
use crate::stock::Stock;
use crate::text::{self, Shape};
use serde::Serialize;

const PT: f64 = 72.0;
const LEADING: f64 = 1.15;
const MIN_TYPE: f64 = 4.0;
const SMALL_TYPE: f64 = 6.0;
/// Printers drift, so content this close to the edge is at risk.
const SAFE: f64 = 0.04;
/// An image fainter than this usually leaves a barcode readable.
const FAINT: f64 = 0.3;
const MIN_DENSITY: f64 = 150.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Problem {
    Overflow,
    Shortened,
    SmallType,
    NarrowBars,
    CannotEncode,
    MissingGlyph,
    Empty,
    OffLabel,
    NearEdge,
    CoversBarcode,
    BehindBarcode,
    LowRes,
}

pub struct Laid {
    pub shape: Shape,
    pub problems: Vec<Problem>,
}

fn value<'a>(e: &'a Element, i: &'a Item) -> &'a str {
    match e.field {
        Field::Barcode | Field::Number => &i.barcode,
        Field::Callnumber => &i.callnumber,
        Field::Title => &i.title,
        Field::Author => &i.author,
        Field::Library => &i.library,
        Field::Collection => &i.collection,
        Field::Location => &i.location,
        Field::Collectioncode => &i.collectioncode,
        Field::Locationcode => &i.locationcode,
        Field::Itemtype => &i.itemtype,
        Field::Volume => &i.volume,
        Field::Copy => &i.copy,
        Field::Text => &e.text,
        Field::Image => &e.image,
    }
}

/// Lays out one field for one item, positioned on the label.
pub fn element(e: &Element, item: &Item) -> Laid {
    let (bw, bh) = (e.w * PT, e.h * PT);
    let (w, h) = if e.rotate % 180 == 90 { (bh, bw) } else { (bw, bh) };
    let mut laid = Laid { shape: Shape::default(), problems: vec![] };
    let v = value(e, item).trim();
    if e.field == Field::Image {
        if crate::image::place(e).is_none() {
            laid.problems.push(Problem::Empty);
        } else if crate::image::density(e) < MIN_DENSITY {
            laid.problems.push(Problem::LowRes);
        }
        return laid;
    }
    if v.is_empty() {
        laid.problems.push(Problem::Empty);
    } else if e.field == Field::Barcode {
        match barcode::encode(e.symbology, v) {
            Some(m) => {
                if barcode::draw(&m, w, h, &mut laid.shape) < barcode::MIN_BAR - 1e-6 {
                    laid.problems.push(Problem::NarrowBars);
                }
            }
            None => laid.problems.push(Problem::CannotEncode),
        }
    } else {
        set_text(e, v, w, h, &mut laid);
    }
    let (ox, oy) = (e.x * PT, e.y * PT);
    laid.shape.map(|x, y| match e.rotate {
        90 => (ox + bw - y, oy + x),
        270 => (ox + y, oy + bh - x),
        _ => (ox + x, oy + y),
    });
    laid
}

fn set_text(e: &Element, v: &str, w: f64, h: f64, laid: &mut Laid) {
    let f = text::font(e.bold);
    if v.chars().any(|c| f.lacks(c)) {
        laid.problems.push(Problem::MissingGlyph);
    }
    let fixed = match (e.field, e.split) {
        (Field::Callnumber, Split::Spaces) => Some(v.split_whitespace().map(String::from).collect()),
        (Field::Callnumber, Split::Lc) => Some(text::split_lc(v)),
        _ => None,
    };
    let lines_at = |size: f64| -> Vec<String> { fixed.clone().unwrap_or_else(|| text::wrap(f, v, size, w)) };
    let tall = |n: usize, size: f64| size * (n as f64 - 1.0) * LEADING + size;
    let fits = |l: &[String], size: f64| tall(l.len(), size) <= h + 0.01 && l.iter().all(|s| f.width(s, size) <= w + 0.01);

    let mut size = e.size;
    let mut lines = lines_at(size);
    if !fits(&lines, size) {
        if e.overflow == Overflow::Shorten {
            let room = (((h - size) / (size * LEADING) + 1e-9).floor().max(0.0) as usize) + 1;
            let cut = lines.len() > room;
            if cut {
                let rest = lines[room - 1..].join(" ");
                lines.truncate(room - 1);
                lines.push(text::shorten(f, &rest, size, w));
            }
            for l in &mut lines {
                if f.width(l, size) > w + 0.01 {
                    *l = text::shorten(f, l, size, w);
                }
            }
            laid.problems.push(if size > h + 0.01 { Problem::Overflow } else { Problem::Shortened });
        } else {
            while size > MIN_TYPE && !fits(&lines, size) {
                size = (size - 0.25).max(MIN_TYPE);
                lines = lines_at(size);
            }
            if !fits(&lines, size) {
                laid.problems.push(Problem::Overflow);
            }
        }
    }
    if size < SMALL_TYPE && size < e.size {
        laid.problems.push(Problem::SmallType);
    }
    // Centre the block on its capitals, which is where the eye reads it.
    let block = size * LEADING * (lines.len() as f64 - 1.0) + f.cap() * size;
    let mut y = (h - block) / 2.0 + f.cap() * size;
    for l in &lines {
        let lw = f.width(l, size);
        let x = match e.align {
            Align::Left => 0.0,
            Align::Center => (w - lw) / 2.0,
            Align::Right => w - lw,
        };
        f.draw(l, size, x, y, &mut laid.shape);
        y += size * LEADING;
    }
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub id: String,
    pub problem: Problem,
    /// How many items it affects, and the first of them.
    pub count: usize,
    pub first: usize,
    /// For a missing glyph, the first such character, named so that staff can look for it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub chars: String,
}

fn name_missing(e: &Element, item: &Item) -> String {
    let f = text::font(e.bold);
    match value(e, item).trim().chars().find(|c| f.lacks(*c)) {
        // An invisible character would look like nothing, or like an empty box, in the message.
        Some(c) if c.is_alphanumeric() => format!("“{c}” (U+{:04X})", c as u32),
        Some(c) => format!("the character U+{:04X}", c as u32),
        None => String::new(),
    }
}

pub fn check(d: &Design, stock: &Stock, items: &[Item]) -> Vec<Finding> {
    let mut out: Vec<Finding> = vec![];
    let mut add = |id: &str, problem, item| match out.iter_mut().find(|f| f.id == id && f.problem == problem) {
        Some(f) => f.count += 1,
        None => out.push(Finding { id: id.into(), problem, count: 1, first: item, chars: String::new() }),
    };
    for e in &d.elements {
        let edge = e.x.min(e.y).min(stock.w - e.x - e.w).min(stock.h - e.y - e.h);
        if edge < -0.001 {
            add(&e.id, Problem::OffLabel, 0);
        } else if edge < SAFE - 0.001 {
            add(&e.id, Problem::NearEdge, 0);
        }
        let hit = |b: &Element| {
            e.x + 0.005 < b.x + b.w && b.x + 0.005 < e.x + e.w && e.y + 0.005 < b.y + b.h && b.y + 0.005 < e.y + e.h
        };
        if d.elements.iter().any(|b| b.field == Field::Barcode && b.id != e.id && hit(b)) {
            let faint = e.field == Field::Image && e.opacity <= FAINT + 1e-9;
            add(&e.id, if faint { Problem::BehindBarcode } else { Problem::CoversBarcode }, 0);
        }
        // An image is the same on every label.
        let some = if e.field == Field::Image { &items[..items.len().min(1)] } else { items };
        for (n, item) in some.iter().enumerate() {
            for p in element(e, item).problems {
                add(&e.id, p, n);
            }
        }
    }
    for f in out.iter_mut().filter(|f| f.problem == Problem::MissingGlyph) {
        if let Some(e) = d.elements.iter().find(|e| e.id == f.id) {
            f.chars = name_missing(e, &items[f.first]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn el(field: &str, extra: &str) -> Element {
        serde_json::from_str(&format!(r#"{{"id":"a","field":"{field}","x":0.1,"y":0.1,"w":1.5,"h":0.4{extra}}}"#)).unwrap()
    }
    fn book() -> Item {
        Item { barcode: "31234000104512".into(), title: "A Brief History of Time: From the Big Bang to Black Holes".into(), ..Item::default() }
    }
    #[test]
    fn long_barcode_in_a_narrow_box_is_flagged() {
        assert_eq!(element(&el("barcode", ""), &book()).problems, [Problem::NarrowBars]);
        assert_eq!(element(&el("barcode", r#","symbology":"code128""#), &book()).problems, []);
    }
    #[test]
    fn long_title_shortens_or_shrinks() {
        assert_eq!(element(&el("title", r#","size":14,"overflow":"shorten""#), &book()).problems, [Problem::Shortened]);
        assert!(!element(&el("title", r#","size":14"#), &book()).problems.contains(&Problem::Shortened));
    }
    #[test]
    fn turned_text_stays_in_its_box() {
        for r in [0, 90, 270] {
            let mut e = el("number", &format!(r#","rotate":{r}"#));
            let (mut right, mut bottom) = (116.0, 36.5);
            if r != 0 {
                (e.w, e.h) = (e.h, e.w);
                (right, bottom) = (bottom, right);
            }
            assert_eq!(element(&e, &book()).problems, []);
            for s in element(&e, &book()).shape.0 {
                if let text::Seg::Line(x, y) = s {
                    assert!(x > 7.0 && x < right && y > 7.0 && y < bottom, "{r}: {x} {y}");
                }
            }
        }
    }
    #[test]
    fn missing_characters_are_named() {
        let d = Design { stock: "5160".into(), elements: vec![el("title", "")] };
        for (title, want) in [("be-- \u{98}Oscar", "the character U+0098"), ("Tao 道", "“道” (U+9053)")] {
            let item = Item { title: title.into(), ..Item::default() };
            let f = check(&d, &crate::stock::find("5160").unwrap(), &[Item { title: "Plain".into(), ..Item::default() }, item]);
            let f = f.iter().find(|f| f.problem == Problem::MissingGlyph).unwrap();
            assert_eq!((f.chars.as_str(), f.first, f.count), (want, 1, 1));
        }
    }
    #[test]
    fn overlap_and_edges_are_reported() {
        let mut t = el("title", "");
        t.id = "t".into();
        t.x = -0.1;
        let d = Design { stock: "5160".into(), elements: vec![el("barcode", ""), t] };
        let f = check(&d, &crate::stock::find("5160").unwrap(), &[book()]);
        assert!(f.iter().any(|f| f.id == "t" && f.problem == Problem::CoversBarcode));
        assert!(f.iter().any(|f| f.id == "t" && f.problem == Problem::OffLabel));
    }
}
