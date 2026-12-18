//! 공급자 등록 순서, 활성 여부, 병렬 조회, 캐시 공유, 개별 서비스 상태 조회

use super::model::{Limit, Llm, ProviderId};
use super::providers::{agy, claude, codex};
use serde_json::{json, Value};
use std::{path::Path, sync::Arc};

/// 사용량 공급자의 최소 계약: 식별자와 조회. 로그인은 선택이다.
pub trait UsageProvider: Send + Sync {
    fn id(&self) -> ProviderId;

    /// 이 서비스의 열. 꺼져 있거나 원본이 아예 없으면 열을 두지 않는다(`None`).
    /// 켜져 있으면 자료가 없어도 열을 둔다.
    fn collect(&self, home: &Path, cfg: &Value) -> Option<Llm>;

    /// 터미널에서 실행할 로그인 명령. 지원하지 않으면 `None`.
    fn login_command(&self, _cfg: &Value) -> Option<String> {
        None
    }
}

/// 조회 결과가 기대는 설정 키. 이 키가 바뀌면 진행 중이던 결과를 버린다.
pub const CONFIG_KEYS: &[&str] = &["agy", "codex"];

/// 덱과 웹이 함께 쓰는 사용량 조회. 공급자마다 캐시 잠금이 따로 있어
/// 느린 Agy SSH 조회가 Codex 상태 응답을 막지 않는다.
pub struct UsageService {
    /// 표시 순서. 조회가 끝난 순서와 상관없다.
    providers: Vec<Arc<dyn UsageProvider>>,
    codex: Arc<codex::Codex>,
    agy: Arc<agy::Agy>,
}

impl Default for UsageService {
    fn default() -> Self {
        let codex = Arc::new(codex::Codex::default());
        let agy = Arc::new(agy::Agy::default());
        Self {
            providers: vec![Arc::new(claude::Claude), codex.clone(), agy.clone()],
            codex,
            agy,
        }
    }
}

impl UsageService {
    /// 주어진 공급자만 이 순서로 조회하는 서비스. 상태 경로는 기본 Codex·Agy를 쓴다.
    #[cfg(test)]
    pub fn with_providers(providers: Vec<Arc<dyn UsageProvider>>) -> Self {
        Self {
            providers,
            ..Self::default()
        }
    }

    /// 원본 조회를 바꾼 Codex·Agy로 만든 기본 서비스
    #[cfg(test)]
    pub(super) fn with_sources(
        codex: fn(&Path) -> codex::Sample,
        agy: fn(&str) -> agy::Sample,
    ) -> Self {
        let codex = Arc::new(codex::Codex::new(codex));
        let agy = Arc::new(agy::Agy::new(agy));
        Self {
            providers: vec![Arc::new(claude::Claude), codex.clone(), agy.clone()],
            codex,
            agy,
        }
    }

    /// 켜진 공급자를 함께 조회해 등록 순서대로 돌려준다.
    pub fn collect(&self, home: &Path, cfg: &Value) -> Vec<Llm> {
        std::thread::scope(|s| {
            let tasks: Vec<_> = self
                .providers
                .iter()
                .map(|p| s.spawn(move || p.collect(home, cfg)))
                .collect();
            tasks
                .into_iter()
                .filter_map(|task| task.join().unwrap())
                .collect()
        })
    }

    /// `/api/codex`: 다른 공급자는 조회하지 않는다.
    pub fn codex_status(&self, home: &Path) -> Value {
        self.codex.status(home)
    }

    /// `/api/agy`: 다른 공급자는 조회하지 않는다.
    pub fn agy_status(&self, target: &str) -> Value {
        self.agy.status(target)
    }

    pub fn login_command(&self, id: ProviderId, cfg: &Value) -> Option<String> {
        self.providers
            .iter()
            .find(|p| p.id() == id)?
            .login_command(cfg)
    }
}

/// 상태 응답은 남은 비율이 아니라 사용률(%)이다.
pub(super) fn usage_status(model: &Llm, checked: i64, state: &str) -> Value {
    let [five, week] = model.windows;
    let used_percent = |window: Limit| window.remaining.map(|r| 100.0 - r * 100.0);
    json!({"state":state,"checked":checked,"five":used_percent(five),"week":used_percent(week)})
}

/// `--fixture`의 원본 응답을 등록 순서대로 읽는다. Claude 열은 늘 있다.
pub fn fixtures(data: &Value) -> Vec<Llm> {
    let mut m = vec![claude::parse(&data["claude"])];
    if let Some(d) = data.get("codex") {
        m.push(codex::parse(d, d.get("rate_limit").is_some()));
    }
    if let Some(d) = data.get("agy") {
        m.push(agy::parse(d, false, false));
    }
    m
}
