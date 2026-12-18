use super::{MarketView, DEFAULT_INDICATORS, INDICATORS, SECTORS, VIEWS};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub views: Vec<usize>,
    pub portfolio: Vec<String>,
    pub sectors: Vec<String>,
    pub movers_count: usize,
    pub indicators: Vec<usize>,
}

fn selection(value: &Value, ids: &[&str]) -> Vec<usize> {
    let mut selected = Vec::new();
    for id in value.as_array().into_iter().flatten() {
        if let Some(index) = ids.iter().position(|&s| id == s) {
            if !selected.contains(&index) {
                selected.push(index);
            }
        }
    }
    if selected.is_empty() {
        (0..ids.len()).collect()
    } else {
        selected
    }
}

pub fn valid_code(code: &str) -> bool {
    code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit())
}

impl Settings {
    pub fn read(cfg: &Value) -> Self {
        let names = |key: &str, defaults: &[&str]| {
            cfg[key]
                .as_array()
                .map(|rows| {
                    rows.iter()
                        .take(10)
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_else(|| defaults.iter().map(|s| s.to_string()).collect())
        };
        Self {
            enabled: cfg["enabled"] == true,
            views: selection(&cfg["views"], &VIEWS.map(MarketView::id)),
            portfolio: names("portfolio", &[]),
            sectors: names("sectors", &SECTORS),
            movers_count: cfg["movers_count"]
                .as_u64()
                .filter(|n| (1..=5).contains(n))
                .unwrap_or(5) as usize,
            indicators: selection(&cfg["macro"], &INDICATORS.map(|item| item.id))
                .into_iter()
                .take(DEFAULT_INDICATORS)
                .collect(),
        }
    }

    /// The position in the user's rotation is never a cache index.
    pub fn changed(&self, other: &Self, view: usize) -> bool {
        self.enabled != other.enabled
            || match VIEWS[view] {
                MarketView::Movers => self.movers_count != other.movers_count,
                MarketView::Portfolio => self.portfolio != other.portfolio,
                MarketView::Sectors => self.sectors != other.sectors,
                MarketView::Macro => self.indicators != other.indicators,
                MarketView::Top | MarketView::Kosdaq => false,
            }
    }
}
