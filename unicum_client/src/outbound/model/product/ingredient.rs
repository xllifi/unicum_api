use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct IngredientProduct {
    pub selection: String,
    pub name: String,
    pub guid: Option<String>,
    pub max: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vends: Option<f64>,
}
