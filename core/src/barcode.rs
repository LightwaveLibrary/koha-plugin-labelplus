use crate::model::Symbology;
use crate::text::Shape;
use barcoders::sym::{codabar::Codabar, code128::Code128, code39::Code39};

/// Blank modules kept clear on each side.
pub const QUIET: f64 = 10.0;
/// Printer dot at 600 dpi, in points. Bars snap to it so they stay even.
const DOT: f64 = 72.0 / 600.0;
/// Below this bar width (7.5 mil, in points) handheld scanners get unreliable.
pub const MIN_BAR: f64 = 0.0075 * 72.0;

pub fn encode(sym: Symbology, s: &str) -> Option<Vec<u8>> {
    if s.is_empty() {
        return None;
    }
    match sym {
        Symbology::Code39 => Some(Code39::new(s).ok()?.encode()),
        Symbology::Codabar => {
            let framed = s.starts_with(|c: char| c.is_ascii_uppercase());
            Some(Codabar::new(if framed { s.into() } else { format!("A{s}A") }).ok()?.encode())
        }
        Symbology::Code128 => {
            // Set C packs digit pairs; anything else uses set B.
            let digits = s.len() % 2 == 0 && s.bytes().all(|b| b.is_ascii_digit());
            Some(Code128::new(format!("{}{s}", if digits { '\u{0106}' } else { '\u{0181}' })).ok()?.encode())
        }
    }
}

/// Draws bars centred in a w x h box and returns the bar width used.
pub fn draw(modules: &[u8], w: f64, h: f64, out: &mut Shape) -> f64 {
    let total = modules.len() as f64 + 2.0 * QUIET;
    let raw = w / total;
    let bar = if raw >= DOT { (raw / DOT + 1e-9).floor() * DOT } else { raw };
    let x0 = (w - modules.len() as f64 * bar) / 2.0;
    let mut i = 0;
    while i < modules.len() {
        let run = modules[i..].iter().take_while(|m| **m == modules[i]).count();
        if modules[i] == 1 {
            out.rect(x0 + i as f64 * bar, 0.0, run as f64 * bar, h);
        }
        i += run;
    }
    bar
}
