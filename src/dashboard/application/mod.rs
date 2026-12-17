//! Dashboard use cases, independent of HTTP and of where the config is kept: prepare a
//! candidate config, check it with the domain rules, persist it through a port, and report
//! what happened. The runtime applies the result to `App`.

pub mod ports;
pub mod service;
