//! LabelPlus core. One layout routine produces the shapes for both the
//! on-screen preview (SVG path data) and the PDF, so they cannot drift apart.
//! Designs use inches with y down; shapes use points (1/72 in) with y down.
pub mod barcode;
pub mod image;
pub mod layout;
pub mod model;
pub mod pdf;
pub mod stock;
pub mod text;

use model::{Design, Item};
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn err(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
pub fn stocks() -> String {
    serde_json::to_string(&stock::all()).unwrap()
}

#[derive(Serialize)]
struct ElementView {
    id: String,
    d: String,
    /// For an image, the SVG matrix that places a unit square.
    #[serde(skip_serializing_if = "Option::is_none")]
    m: Option<[f64; 6]>,
}

/// Preview of one label: SVG path data per element, in points.
#[wasm_bindgen]
pub fn render_label(design: &str, item: &str) -> Result<String, JsError> {
    let design: Design = serde_json::from_str(design).map_err(err)?;
    let item: Item = serde_json::from_str(item).map_err(err)?;
    let out: Vec<ElementView> = design
        .elements
        .iter()
        .map(|e| ElementView {
            id: e.id.clone(),
            d: layout::element(e, &item).shape.svg(),
            // PDF images start at the bottom, SVG images at the top.
            m: image::place(e).map(|[a, b, c, d, x, y]| [a, b, -c, -d, x + c, y + d]),
        })
        .collect();
    serde_json::to_string(&out).map_err(err)
}

/// Problems across every item, so a long title on book 40 is caught on screen.
#[wasm_bindgen]
pub fn check(design: &str, items: &str) -> Result<String, JsError> {
    let design: Design = serde_json::from_str(design).map_err(err)?;
    let items: Vec<Item> = serde_json::from_str(items).map_err(err)?;
    let stock = stock::find(&design.stock).ok_or_else(|| err("Unknown label stock"))?;
    serde_json::to_string(&layout::check(&design, &stock, &items)).map_err(err)
}

#[wasm_bindgen]
pub fn render_pdf(design: &str, items: &str, options: &str) -> Result<Vec<u8>, JsError> {
    let design: Design = serde_json::from_str(design).map_err(err)?;
    let items: Vec<Item> = serde_json::from_str(items).map_err(err)?;
    let options: pdf::Options = serde_json::from_str(options).map_err(err)?;
    pdf::sheet(&design, &items, &options).map_err(err)
}
