//! The OS app catalog (`crate::apps`: Spotlight search, bundle checks, icon extraction).

use crate::dashboard::application::ports::AppCatalog;
use serde_json::Value;
use std::collections::BTreeMap;

pub struct SystemApps;

impl AppCatalog for SystemApps {
    fn list(&self) -> BTreeMap<String, &'static str> {
        crate::apps::catalog()
    }

    fn pick(&self, path: &str) -> Option<Value> {
        crate::apps::pick(path)
    }

    fn installed(&self, path: &str) -> bool {
        crate::apps::installed(path)
    }
}
