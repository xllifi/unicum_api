use serde::{Deserialize, Serialize};

pub mod product;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct User {
    pub token: String,
}
