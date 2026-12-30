use crate::image::{self, Picture};
use crate::layout;
use crate::model::{Design, Field, Item};
use crate::stock::{self, PAGE_H, PAGE_W};
use crate::text::Seg;
use serde::Deserialize;
use std::fmt::Write;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Options {
    /// First label to use, counting from 0, for a partly used sheet.
    pub start: usize,
    /// Printer adjustment in inches; positive moves right and down.
    pub shift_x: f64,
    pub shift_y: f64,
    /// Draw label edges, for a test print on plain paper.
    pub outlines: bool,
}

pub fn sheet(d: &Design, items: &[Item], o: &Options) -> Result<Vec<u8>, String> {
    let s = stock::find(&d.stock).ok_or("Unknown label stock")?;
    let per = s.per_sheet();
    if o.start >= per {
        return Err("The starting label is not on the sheet".into());
    }
    // Each picture is stored once, however many labels show it.
    let mut pictures: Vec<(&str, Picture)> = vec![];
    let mut art = String::new();
    let mut fades = String::new();
    for e in d.elements.iter().filter(|e| e.field == Field::Image) {
        let Some(m) = image::place(e) else { continue };
        let at = match pictures.iter().position(|p| p.0 == e.image) {
            Some(at) => at,
            None => {
                pictures.push((&e.image, image::decode(&e.image).ok_or("An image on the label could not be read. Remove it and add it again")?));
                pictures.len() - 1
            }
        };
        let g = fades.matches("/ca").count();
        let _ = write!(fades, "/G{g}<</ca {:.2}>>", e.opacity.clamp(0.0, 1.0));
        let _ = writeln!(art, "q /G{g} gs {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} cm /I{at} Do Q", m[0], m[1], m[2], m[3], m[4], m[5]);
    }
    let page_count = (o.start + items.len()).div_ceil(per).max(1);
    let mut pages = vec![];
    for p in 0..page_count {
        // Flip to y down, in points, and apply the printer adjustment.
        let mut c = format!("1 0 0 -1 {:.3} {:.3} cm\n", o.shift_x * 72.0, (PAGE_H - o.shift_y) * 72.0);
        if o.outlines {
            c.push_str("q 0.6 G 0.5 w\n");
            for slot in 0..per {
                let (x, y) = s.origin(slot);
                let _ = writeln!(c, "{:.3} {:.3} {:.3} {:.3} re S", x * 72.0, y * 72.0, s.w * 72.0, s.h * 72.0);
            }
            c.push_str("Q\n");
        }
        for slot in 0..per {
            let Some(item) = (p * per + slot).checked_sub(o.start).and_then(|i| items.get(i)) else { continue };
            let (x, y) = s.origin(slot);
            // Clip so that nothing can land on a neighbouring label.
            let _ = writeln!(c, "q 1 0 0 1 {:.3} {:.3} cm 0 0 {:.3} {:.3} re W n", x * 72.0, y * 72.0, s.w * 72.0, s.h * 72.0);
            // Images go behind everything else, as on screen.
            c.push_str(&art);
            for e in d.elements.iter().filter(|e| e.field != Field::Image) {
                for seg in &layout::element(e, item).shape.0 {
                    let _ = match *seg {
                        Seg::Move(x, y) => writeln!(c, "{x:.3} {y:.3} m"),
                        Seg::Line(x, y) => writeln!(c, "{x:.3} {y:.3} l"),
                        Seg::Cubic(a, b, e, f, x, y) => writeln!(c, "{a:.3} {b:.3} {e:.3} {f:.3} {x:.3} {y:.3} c"),
                        Seg::Close => writeln!(c, "h"),
                    };
                }
                c.push_str("f\n");
            }
            c.push_str("Q\n");
        }
        pages.push(c);
    }
    Ok(write(&pages, &pictures, &fades))
}

fn write(pages: &[String], pictures: &[(&str, Picture)], fades: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.6\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    let mut obj = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", offsets.len()).bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    };
    // Print dialogs that honour this open at 100% instead of "fit to page".
    obj(&mut out, b"<</Type/Catalog/Pages 2 0 R/ViewerPreferences<</PrintScaling/None>>>>");
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 3 + i * 2)).collect();
    obj(&mut out, format!("<</Type/Pages/Count {}/Kids[{}]>>", pages.len(), kids.join(" ")).as_bytes());
    let first = 3 + pages.len() * 2;
    let refs: String = (0..pictures.len()).map(|i| format!("/I{i} {} 0 R", first + i * 2)).collect();
    let resources = if refs.is_empty() { String::new() } else { format!("/XObject<<{refs}>>/ExtGState<<{fades}>>") };
    for (i, page) in pages.iter().enumerate() {
        let dict = format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<<{resources}>>/Contents {} 0 R>>",
            PAGE_W * 72.0, PAGE_H * 72.0, 4 + i * 2
        );
        obj(&mut out, dict.as_bytes());
        let z = miniz_oxide::deflate::compress_to_vec_zlib(page.as_bytes(), 6);
        let mut body = format!("<</Length {}/Filter/FlateDecode>>stream\n", z.len()).into_bytes();
        body.extend(z);
        body.extend(b"\nendstream");
        obj(&mut out, &body);
    }
    // Two objects each: the picture, then its transparency or a placeholder.
    for (i, (_, p)) in pictures.iter().enumerate() {
        let stream = |space: &str, extra: &str, filter: &str, data: &[u8]| {
            let mut b = format!(
                "<</Type/XObject/Subtype/Image/Width {}/Height {}/ColorSpace/{space}/BitsPerComponent 8{extra}/Filter/{filter}/Length {}>>stream\n",
                p.w, p.h, data.len()
            ).into_bytes();
            b.extend(data);
            b.extend(b"\nendstream");
            b
        };
        let mask = if p.alpha.is_some() { format!("/SMask {} 0 R", first + i * 2 + 1) } else { String::new() };
        let space = if p.channels == 1 { "DeviceGray" } else { "DeviceRGB" };
        obj(&mut out, &stream(space, &mask, if p.jpeg { "DCTDecode" } else { "FlateDecode" }, &p.data));
        match &p.alpha {
            Some(a) => obj(&mut out, &stream("DeviceGray", "", "FlateDecode", a)),
            None => obj(&mut out, b"null"),
        }
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        let _ = write!(tail, "{o:010} 00000 n \n");
    }
    let _ = write!(tail, "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1);
    out.extend(tail.bytes());
    out
}
