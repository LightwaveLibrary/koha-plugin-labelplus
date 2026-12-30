//! Pictures on a label. The page turns every upload into a plain PNG or JPEG
//! before it gets here, so nothing else is accepted.
use crate::model::Element;
use base64::{engine::general_purpose::STANDARD, Engine};

/// Far above what the page produces; stops a tiny file that unpacks to gigabytes.
const MAX_SIDE: u32 = 4000;

pub struct Picture {
    pub w: u32,
    pub h: u32,
    /// 1 for gray, 3 for RGB.
    pub channels: u8,
    pub jpeg: bool,
    /// The JPEG file itself, or zlib-packed samples.
    pub data: Vec<u8>,
    /// Zlib-packed alpha, when any of it is see-through.
    pub alpha: Option<Vec<u8>>,
}

pub fn decode(url: &str) -> Option<Picture> {
    if let Some(b) = url.strip_prefix("data:image/png;base64,") {
        png(&STANDARD.decode(b).ok()?)
    } else {
        jpeg(STANDARD.decode(url.strip_prefix("data:image/jpeg;base64,")?).ok()?)
    }
}

fn pack(b: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(b, 6)
}

fn png(bytes: &[u8]) -> Option<Picture> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().ok()?;
    let (w, h) = (r.info().width, r.info().height);
    if w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    let mut buf = vec![0; r.output_buffer_size()?];
    let n = r.next_frame(&mut buf).ok()?.buffer_size();
    let (kind, _) = r.output_color_type();
    let step = kind.samples();
    let (mut rgb, mut alpha) = (vec![], vec![]);
    for p in buf[..n].chunks_exact(step) {
        match step {
            1 | 2 => rgb.extend([p[0]; 3]),
            _ => rgb.extend(&p[..3]),
        }
        alpha.push(if step % 2 == 0 { p[step - 1] } else { 255 });
    }
    // Black artwork stays pure black toner, not a color mix.
    let clear = alpha.iter().any(|a| *a < 255);
    let gray = rgb.chunks_exact(3).zip(&alpha).all(|(p, a)| *a == 0 || (p[0] == p[1] && p[1] == p[2]));
    let (channels, samples) = if gray { (1, rgb.iter().step_by(3).copied().collect()) } else { (3, rgb) };
    Some(Picture { w, h, channels, jpeg: false, data: pack(&samples), alpha: clear.then(|| pack(&alpha)) })
}

fn jpeg(data: Vec<u8>) -> Option<Picture> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    loop {
        let head = data.get(i..i + 4)?;
        if head[0] != 0xFF {
            return None;
        }
        let len = u16::from_be_bytes([head[2], head[3]]) as usize;
        // Frame headers are C0 to CF, except three that mean something else.
        if matches!(head[1], 0xC0..=0xCF) && !matches!(head[1], 0xC4 | 0xC8 | 0xCC) {
            let s = data.get(i + 4..i + 10)?;
            let (h, w) = (u16::from_be_bytes([s[1], s[2]]) as u32, u16::from_be_bytes([s[3], s[4]]) as u32);
            let ok = s[0] == 8 && matches!(s[5], 1 | 3) && w > 0 && h > 0;
            return ok.then_some(Picture { w, h, channels: s[5], jpeg: true, data, alpha: None });
        }
        i += 2 + len;
    }
}

/// Where the picture goes: a PDF matrix for a unit square, in points, y down.
/// It keeps its shape and sits in the middle of its box.
pub fn place(e: &Element) -> Option<[f64; 6]> {
    if e.image.is_empty() || e.iw == 0 || e.ih == 0 {
        return None;
    }
    let (ox, oy, bw, bh) = (e.x * 72.0, e.y * 72.0, e.w * 72.0, e.h * 72.0);
    let (w, h) = if e.rotate % 180 == 90 { (bh, bw) } else { (bw, bh) };
    let k = (w / e.iw as f64).min(h / e.ih as f64);
    let (fw, fh) = (e.iw as f64 * k, e.ih as f64 * k);
    let (fx, fy) = ((w - fw) / 2.0, (h - fh) / 2.0);
    Some(match e.rotate {
        90 => [0.0, fw, fh, 0.0, ox + bw - fy - fh, oy + fx],
        270 => [0.0, -fw, -fh, 0.0, ox + fy + fh, oy + bh - fx],
        _ => [fw, 0.0, 0.0, -fh, ox + fx, oy + fy + fh],
    })
}

/// Pixels per inch as printed.
pub fn density(e: &Element) -> f64 {
    place(e).map_or(f64::MAX, |m| e.iw as f64 * 72.0 / (m[0].abs() + m[1].abs()))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn sample(color: png::ColorType, px: &[u8]) -> String {
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, 2, 1);
        e.set_color(color);
        e.write_header().unwrap().write_image_data(px).unwrap();
        format!("data:image/png;base64,{}", STANDARD.encode(out))
    }
    #[test]
    fn png_kinds() {
        let p = decode(&sample(png::ColorType::Rgba, &[0, 0, 0, 255, 9, 0, 0, 0])).unwrap();
        assert_eq!((p.w, p.h, p.channels, p.alpha.is_some()), (2, 1, 1, true));
        let p = decode(&sample(png::ColorType::Rgb, &[200, 0, 0, 0, 0, 9])).unwrap();
        assert_eq!((p.channels, p.alpha.is_some()), (3, false));
    }
    #[test]
    fn other_content_is_refused() {
        for bad in ["", "https://example.org/a.png", "data:image/svg+xml;base64,PHN2Zy8+", "data:image/png;base64,AAAA", "data:image/jpeg;base64,/9j/", "data:image/jpeg;base64,/9j/4AAA"] {
            assert!(decode(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn placed_corners_stay_in_the_box() {
        for (rotate, w, h) in [(0, 1.0, 0.5), (90, 0.5, 1.0), (270, 0.5, 1.0)] {
            let e: Element = serde_json::from_value(serde_json::json!({"id":"a","field":"image","x":0.2,"y":0.3,"w":w,"h":h,"rotate":rotate,"image":"-","iw":200,"ih":100})).unwrap();
            let m = place(&e).unwrap();
            let xs = [m[4], m[4] + m[0] + m[2]];
            let ys = [m[5], m[5] + m[1] + m[3]];
            let near = |a: f64, b: f64| (a - b * 72.0).abs() < 1e-6;
            assert!(near(xs[0].min(xs[1]), 0.2) && near(xs[0].max(xs[1]), 0.2 + w), "{rotate} {xs:?}");
            assert!(near(ys[0].min(ys[1]), 0.3) && near(ys[0].max(ys[1]), 0.3 + h), "{rotate} {ys:?}");
            assert!((density(&e) - 200.0).abs() < 1e-6);
        }
    }
}
