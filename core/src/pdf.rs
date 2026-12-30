use crate::layout;
use crate::model::{Design, Item};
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
            for e in &d.elements {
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
    Ok(write(&pages))
}

fn write(pages: &[String]) -> Vec<u8> {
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
    for (i, page) in pages.iter().enumerate() {
        let dict = format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<<>>/Contents {} 0 R>>",
            PAGE_W * 72.0, PAGE_H * 72.0, 4 + i * 2
        );
        obj(&mut out, dict.as_bytes());
        let z = miniz_oxide::deflate::compress_to_vec_zlib(page.as_bytes(), 6);
        let mut body = format!("<</Length {}/Filter/FlateDecode>>stream\n", z.len()).into_bytes();
        body.extend(z);
        body.extend(b"\nendstream");
        obj(&mut out, &body);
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
