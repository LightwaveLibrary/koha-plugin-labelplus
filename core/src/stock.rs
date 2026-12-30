use serde::Serialize;

/// Sheet geometry in inches, on US Letter.
#[derive(Clone, Debug, Serialize)]
pub struct Stock {
    pub id: &'static str,
    pub parts: &'static [&'static str],
    pub name: &'static str,
    pub w: f64,
    pub h: f64,
    pub cols: u32,
    pub rows: u32,
    pub left: f64,
    pub top: f64,
    pub dx: f64,
    pub dy: f64,
    pub radius: f64,
}

pub const PAGE_W: f64 = 8.5;
pub const PAGE_H: f64 = 11.0;

impl Stock {
    pub fn per_sheet(&self) -> usize {
        (self.cols * self.rows) as usize
    }
    /// Top left corner of a label; labels run across, then down.
    pub fn origin(&self, slot: usize) -> (f64, f64) {
        let (c, r) = (slot as u32 % self.cols, slot as u32 / self.cols);
        (self.left + c as f64 * self.dx, self.top + r as f64 * self.dy)
    }
}

pub fn find(id: &str) -> Option<Stock> {
    all().into_iter().find(|s| s.id == id)
}

const T: f64 = 1.0 / 3.0;

/// Geometry follows the gLabels template database, except 5160 and 5167,
/// which use the margins and pitch of the common Word layouts.
pub fn all() -> Vec<Stock> {
    #[rustfmt::skip]
    let rows = vec![
        Stock { id: "5160", parts: &["5160", "8160", "5260", "8460"], name: "Address", w: 2.625, h: 1.0, cols: 3, rows: 10, left: 0.1875, top: 0.5, dx: 2.75, dy: 1.0, radius: 0.0625 },
        Stock { id: "5167", parts: &["5167", "8167", "5267"], name: "Return address", w: 1.75, h: 0.5, cols: 4, rows: 20, left: 0.3, top: 0.5, dx: 2.05, dy: 0.5, radius: 0.0625 },
        Stock { id: "5366", parts: &["5366", "8366"], name: "File folder", w: 3.4375, h: 2.0 * T, cols: 2, rows: 15, left: 0.53125, top: 0.5, dx: 4.0, dy: 2.0 * T, radius: 0.0625 },
        Stock { id: "5161", parts: &["5161"], name: "Address", w: 4.0, h: 1.0, cols: 2, rows: 10, left: 0.15625, top: 0.5, dx: 4.1875, dy: 1.0, radius: 0.0625 },
        Stock { id: "5162", parts: &["5162", "8162", "5262"], name: "Address", w: 4.0, h: 4.0 * T, cols: 2, rows: 7, left: 0.15625, top: 2.5 * T, dx: 4.1875, dy: 4.0 * T, radius: 0.0625 },
        Stock { id: "5163", parts: &["5163", "5263", "8163"], name: "Shipping", w: 4.0, h: 2.0, cols: 2, rows: 5, left: 0.15625, top: 0.5, dx: 4.1875, dy: 2.0, radius: 0.125 },
        Stock { id: "5164", parts: &["5164", "5264", "8164"], name: "Parcel", w: 4.0, h: 10.0 * T, cols: 2, rows: 3, left: 0.15625, top: 0.5, dx: 4.1875, dy: 10.0 * T, radius: 0.125 },
        Stock { id: "5168", parts: &["5168"], name: "Large shipping", w: 3.5, h: 5.0, cols: 2, rows: 2, left: 0.5, top: 0.5, dx: 4.0, dy: 5.0, radius: 0.0625 },
        Stock { id: "5371", parts: &["5371"], name: "Business card", w: 3.5, h: 2.0, cols: 2, rows: 5, left: 0.75, top: 0.5, dx: 3.5, dy: 2.0, radius: 0.0 },
        Stock { id: "5395", parts: &["5395", "8395"], name: "Adhesive badge", w: 3.375, h: 7.0 * T, cols: 2, rows: 4, left: 0.6875, top: 1.75 * T, dx: 3.75, dy: 2.5, radius: 0.1875 },
    ];
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grids_are_centred_and_fit_the_page() {
        for s in all() {
            let right = PAGE_W - s.left - (s.cols - 1) as f64 * s.dx - s.w;
            let bottom = PAGE_H - s.top - (s.rows - 1) as f64 * s.dy - s.h;
            assert!((right - s.left).abs() < 0.002, "{} right {right}", s.id);
            assert!((bottom - s.top).abs() < 0.002, "{} bottom {bottom}", s.id);
            assert!(s.dx >= s.w && s.dy >= s.h - 1e-9, "{} overlaps", s.id);
        }
    }
}
