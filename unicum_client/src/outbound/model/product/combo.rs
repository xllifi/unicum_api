use serde::{Deserialize, Serialize};

use super::CommonProductFields;

#[derive(Debug, Serialize, Deserialize)]
pub struct ComboProduct {
    #[serde(flatten)]
    pub common: CommonProductFields,
    pub contents: Vec<ComboContent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ComboContent {
    #[serde(rename = "type")]
    pub item_type: ComboItemType,
    pub selection: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ComboItemType {
    Coffee,
    Snack,
}
