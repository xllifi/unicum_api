use serde::{Deserialize, Serialize};
use time::Month;
use uuid::Uuid;

pub type MachineId = Uuid;

pub type MachineState = Vec<MachineStateEntry>;
pub type MachineStateUpdate = Vec<MachineStateUpdateEntry>;
pub type MachineSales = Vec<MachineSalesEntry>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EncashmentTarget {
    Previous { id: String, encashed_at: i64 },
    Next,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Machine {
    pub guid: Uuid,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub row: u8,
    pub col: u8,
    pub name: String,
}

impl Product {
    pub fn new(row: u8, col: u8, name: impl Into<String>) -> Self {
        Self {
            row,
            col,
            name: name.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineStateEntry {
    pub product: Product,
    pub price: f32,

    pub max: u64,
    pub cur: i8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineStateUpdateEntry {
    pub row: u8,
    pub col: u8,
    pub cur: i8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineSalesEntry {
    pub date: Date,
    pub product: Product,
    /// Number of units sold
    pub count: u32,
    /// Combined price of all units sold
    pub total_price: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Date {
    pub day: u8,
    pub month: Month,
    pub year: i32,
}

impl Ord for Date {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.year, self.month, self.day).cmp(&(other.year, other.month, other.day))
    }
}

impl PartialOrd for Date {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
