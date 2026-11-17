use serde::{Deserialize, Serialize};

use super::CommonProductFields;

#[derive(Debug, Serialize, Deserialize)]
pub struct SingleItemProduct {
    #[serde(flatten)]
    pub common: CommonProductFields,
    #[serde(flatten)]
    pub metrics: SingleItemMetrics,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SingleItemMetrics {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_error: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av_price: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_cl1_error: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av_price_cl1: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_cl2_error: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av_price_cl2: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_cl3_error: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub av_price_cl3: Option<i64>,
}
