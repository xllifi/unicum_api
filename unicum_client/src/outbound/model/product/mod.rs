use self::{combo::ComboProduct, ingredient::IngredientProduct, single::SingleItemProduct};
use serde::{Deserialize, Serialize};

pub mod combo;
pub mod ingredient;
pub mod single;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum UpstreamProduct {
    Snack(Box<SingleItemProduct>),
    Coffee(Box<SingleItemProduct>),
    Combo(Box<ComboProduct>),
    Ingredient(IngredientProduct),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CommonProductFields {
    #[serde(rename = "articleID", skip_serializing_if = "Option::is_none")]
    pub article_id: Option<u16>,
    #[serde(rename = "productID")]
    pub product_id: u64,
    pub pid_default: Option<bool>,
    pub selection: String,
    pub name: String,
    pub guid: Option<String>,
    pub max: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<i8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vends: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failures: Option<u32>,
    pub decimal: u8,
    pub price: i64,
    /// `None` means the cash price applies.
    pub price_cl1: Option<i64>,
    /// `None` means the cash price applies.
    pub price_cl2: Option<i64>,
    /// `None` means the cash price applies.
    pub price_cl3: Option<i64>,
    /// `None` or a value outside 0..=15 leaves the machine's tax unchanged.
    pub tax: Option<i64>,
    /// `None` leaves the barcode unchanged; an empty string clears it.
    pub gtin: Option<String>,
    /// `None` or a value outside 0..=3 leaves marking unchanged.
    pub marktype: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    #[serde(rename = "iconID", skip_serializing_if = "Option::is_none")]
    pub icon_id: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fresh: Option<bool>,
    pub ingredients: Vec<f64>,
}
