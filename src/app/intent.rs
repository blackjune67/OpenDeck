//! 런타임에 넘기는 요청과 조회 대상

use crate::features::usage;
use crate::integrations::machines;
use crate::system::controls;
use serde_json::Value;

/// 배경에서 조회하는 데이터 묶음
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Feed {
    Limits,
    Machines(Option<usize>),
    Market(usize),
}

impl Feed {
    /// 조회 결과가 기대는 설정이 바뀌었는지
    pub fn config_changed(self, before: &Value, after: &Value) -> bool {
        let keys: &[&str] = match self {
            Self::Limits => usage::CONFIG_KEYS,
            Self::Machines(_) => &["machines", "external_drives"],
            Self::Market(id) => {
                use crate::features::market::Settings;
                let current = Settings::read(&after["market"]);
                return !current.views.contains(&id)
                    || current.changed(&Settings::read(&before["market"]), id);
            }
        };
        keys.iter().any(|&key| before[key] != after[key])
    }
}

/// 상태 전이가 남긴, 런타임이 실행할 일
pub enum Intent {
    LaunchApp(String),
    Refresh(Feed),
    Brightness(usize),
    System(controls::Job),
    Profile(String),
    OpenHeatTab,
    /// 서비스 로그인 터미널 열기
    Login(usage::ProviderId),
    Cleanup(Box<machines::Machine>, machines::Action),
}
