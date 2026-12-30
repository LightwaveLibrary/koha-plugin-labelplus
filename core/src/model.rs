use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Item {
    pub barcode: String,
    pub callnumber: String,
    pub title: String,
    pub author: String,
    pub library: String,
    pub collection: String,
    pub location: String,
    pub collectioncode: String,
    pub locationcode: String,
    pub itemtype: String,
    pub volume: String,
    pub copy: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Barcode,
    Number,
    Callnumber,
    Title,
    Author,
    Library,
    Collection,
    Location,
    Collectioncode,
    Locationcode,
    Itemtype,
    Volume,
    Copy,
    Text,
    Image,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

/// How a call number breaks into lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Split {
    #[default]
    None,
    Spaces,
    Lc,
}

/// What to do when text is too big for its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Overflow {
    #[default]
    Shrink,
    Shorten,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Symbology {
    #[default]
    Code39,
    Code128,
    Codabar,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Element {
    pub id: String,
    pub field: Field,
    /// Box on the label, in inches from its top left corner.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// 0, 90 or 270 degrees clockwise.
    #[serde(default)]
    pub rotate: u16,
    #[serde(default = "ten")]
    pub size: f64,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub split: Split,
    #[serde(default)]
    pub overflow: Overflow,
    #[serde(default)]
    pub symbology: Symbology,
    /// Fixed wording, for `Field::Text`.
    #[serde(default)]
    pub text: String,
    /// For `Field::Image`: a PNG or JPEG data address, and its size in pixels.
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub iw: u32,
    #[serde(default)]
    pub ih: u32,
    #[serde(default = "one")]
    pub opacity: f64,
}

fn one() -> f64 {
    1.0
}

fn ten() -> f64 {
    10.0
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Design {
    pub stock: String,
    pub elements: Vec<Element>,
}
