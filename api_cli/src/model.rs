use std::fmt::Display;

use bitflags::bitflags;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct User {
    pub username: String,
    pub password_hash: String,
    #[sqlx(try_from = "i32")]
    pub permissions: Permissions,
}

bitflags! {
    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
    pub struct Permissions: u32 {
        const STOCK_READ    = 0b0000_0001;
        const STOCK_WRITE   = 0b0000_0010;
        const UNUSED        = 0b0000_0100;
        const SALES_READ    = 0b0000_1000;
    }
}

impl Display for Permissions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

impl TryFrom<i32> for Permissions {
    type Error = String;
    fn try_from(value: i32) -> Result<Self, Self::Error> {
        let bits = value as u32;
        Permissions::from_bits(bits).ok_or("Invalid bitmask value".into())
    }
}

impl From<Permissions> for i32 {
    fn from(value: Permissions) -> Self {
        value.bits() as i32
    }
}
