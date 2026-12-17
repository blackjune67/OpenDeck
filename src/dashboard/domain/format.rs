//! The layout format of a config. Format 1 keeps keys 1–10 of the first home page in two
//! places (the layout and a profile key over it); format 2 keeps them in the layout only.
//! See [`super::migration`] for the move from one to the other.

use serde_json::Value;

/// The layout format this build writes.
pub const FORMAT: u64 = 2;

/// The layout format of a config. Configs from before the field are format 1.
pub fn format(cfg: &Value) -> u64 {
    cfg["layout_format"].as_u64().unwrap_or(1)
}

pub fn is_current(cfg: &Value) -> bool {
    format(cfg) >= FORMAT
}
