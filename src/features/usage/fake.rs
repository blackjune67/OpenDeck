//! 시험용 가짜 공급자. 실제 CLI·네트워크 없이 서비스 수와 순서를 바꿔 본다.

use super::model::{Llm, ProviderId};
use super::service::{UsageProvider, UsageService};
use serde_json::Value;
use std::{
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

pub struct Fake {
    id: ProviderId,
    name: &'static str,
    /// 5시간 기간의 남은 비율과 리셋 시각
    five: Option<(f64, i64)>,
    /// 조회에 걸리는 시간
    delay: std::time::Duration,
    pub calls: AtomicUsize,
}

impl Fake {
    pub fn new(id: &'static str, name: &'static str) -> Self {
        Self {
            id: ProviderId::new(id),
            name,
            five: None,
            delay: std::time::Duration::ZERO,
            calls: AtomicUsize::new(0),
        }
    }

    pub fn id_str(&self) -> &'static str {
        self.id.as_str()
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn with_delay(mut self, ms: u64) -> Self {
        self.delay = std::time::Duration::from_millis(ms);
        self
    }

    pub fn with_five(mut self, remaining: f64, reset: i64) -> Self {
        self.five = Some((remaining, reset));
        self
    }
}

impl UsageProvider for Fake {
    fn id(&self) -> ProviderId {
        self.id
    }

    fn collect(&self, _home: &Path, _cfg: &Value) -> Option<Llm> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.delay);
        let mut m = Llm::new(self.id, self.name, "#7aa2f7");
        if let Some((remaining, reset)) = self.five {
            m.windows[0].remaining = Some(remaining);
            m.windows[0].reset = Some(reset);
        }
        Some(m)
    }
}

/// 가짜 공급자만으로 조회한 결과
pub fn collect(providers: Vec<Fake>) -> Vec<Llm> {
    let providers = providers
        .into_iter()
        .map(|p| Arc::new(p) as Arc<dyn UsageProvider>)
        .collect();
    UsageService::with_providers(providers).collect(Path::new("/nonexistent"), &Value::Null)
}
