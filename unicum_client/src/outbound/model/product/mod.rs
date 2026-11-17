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
    pub product_id: u16,
    pub selection: String,
    pub name: String,
    pub guid: Option<String>,
    pub max: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<i8>,
    pub vends: u32,
    pub blocked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failures: Option<u32>,
    pub decimal: u8,
    pub price: i64,
    pub price_cl1: i64,
    pub price_cl2: i64,
    pub price_cl3: i64,
    pub ingredients: Vec<f64>,
}
