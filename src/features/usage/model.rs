//! 사용량 공통 모델. 표시 이름과 식별자를 나눈다.

/// 5시간 한도 기간(초)
pub(super) const FIVE: i64 = 18000;
/// 주간 한도 기간(초)
pub(super) const WEEK: i64 = 604800;

/// 공급자 식별자. 저장·선택에 쓰며 화면 이름과는 별개다.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ProviderId(&'static str);

impl ProviderId {
    pub const CLAUDE: Self = Self("claude");
    pub const CODEX: Self = Self("codex");
    pub const AGY: Self = Self("agy");

    /// 내장 공급자는 위 상수를 쓴다.
    #[cfg(test)]
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }

    /// 조회 결과가 없어 표시 이름을 모를 때 쓰는 이름
    pub fn label(self) -> String {
        self.0.to_ascii_uppercase()
    }
}

/// 한 기간의 남은 비율과 리셋 시각
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Limit {
    /// 0~1의 남은 비율
    pub(super) remaining: Option<f64>,
    pub(super) reset: Option<i64>,
    pub(super) span: i64,
}

/// 한 서비스의 조회 결과. 5시간과 주간 두 기간을 둔다.
#[derive(Clone, Debug)]
pub struct Llm {
    pub id: ProviderId,
    /// 화면 이름
    pub name: &'static str,
    pub(super) color: &'static str,
    pub(super) windows: [Limit; 2],
    /// 로그인이 필요하다.
    pub login: bool,
    /// 원격 수집기 결과다. 로그인은 그 컴퓨터에서 한다.
    pub collector: bool,
}

impl Llm {
    pub(super) fn new(id: ProviderId, name: &'static str, color: &'static str) -> Self {
        Self {
            id,
            name,
            color,
            windows: [
                Limit {
                    span: FIVE,
                    ..Limit::default()
                },
                Limit {
                    span: WEEK,
                    ..Limit::default()
                },
            ],
            login: false,
            collector: false,
        }
    }
}
