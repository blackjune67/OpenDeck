use serde::{Deserialize, Serialize};

/// Fixed identities. The user may change their order, never the feed/cache index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketView {
    Top,
    Kosdaq,
    Movers,
    Portfolio,
    Sectors,
    Macro,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Quote {
    pub name: String,
    pub change: Option<f64>,
    pub price: String,
    pub code: String,
    pub value: Option<String>,
    pub note: Option<String>,
    pub unavailable: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Index {
    pub name: String,
    pub price: String,
    pub change: Option<f64>,
    pub status: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub quotes: Option<Vec<Quote>>,
    pub indices: Vec<Index>,
    pub breadth: (i64, i64),
    pub failed: bool,
}
