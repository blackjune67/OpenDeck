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

/// Key 1–10 of the first home page (`btn:0`–`btn:9`).
pub fn is_top_key(key: &str) -> bool {
    matches!(
        key.strip_prefix("btn:").and_then(|n| n.parse::<u8>().ok()),
        Some(0..=9)
    )
}

/// Keys 1–10 left in profile keys of a format-2 config, active and trashed profiles: an
/// older OpenDeck can write them back. The deck ignores them; they wait for the move.
pub fn leftovers(cfg: &Value) -> usize {
    // Only this build's format: a newer one is read only and its keys are its own.
    if format(cfg) != FORMAT {
        return 0;
    }
    ["items", "trash"]
        .iter()
        .flat_map(|b| cfg["profiles"][*b].as_array().into_iter().flatten())
        .filter_map(|p| p["assignments"].as_object())
        .map(|m| m.keys().filter(|k| is_top_key(k)).count())
        .sum()
}
