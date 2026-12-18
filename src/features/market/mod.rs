//! Stable view identifiers and provider-independent market rules.
mod catalog;
mod model;
mod settings;
#[cfg(test)]
mod tests;
mod views;

pub use catalog::{Indicator, DEFAULT_INDICATORS, INDICATORS, SECTORS, VIEWS};
pub use model::{Index, MarketView, Quote, Snapshot};
pub use settings::{valid_code, Settings};
pub use views::{movers, slots};
