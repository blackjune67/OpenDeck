//! 런타임에 넘기는 요청과 조회 대상

use crate::features::usage;
use crate::integrations::{agents, machines, worktrees};
use crate::system::controls;
use serde_json::Value;

/// 배경에서 조회하는 데이터 묶음
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Feed {
    Limits,
    Agents,
    Machines(Option<usize>),
    Market(usize),
    Worktrees,
}

impl Feed {
    /// 조회 결과가 기대는 설정이 바뀌었는지
    pub fn config_changed(self, before: &Value, after: &Value) -> bool {
        let keys: &[&str] = match self {
            Self::Limits => usage::CONFIG_KEYS,
            Self::Agents => &["hooks"],
            Self::Machines(_) => &["machines", "external_drives"],
            Self::Market(_) => &["market"],
            Self::Worktrees => &["studio"],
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
    Focus(agents::Session),
    /// 서비스 로그인 터미널 열기
    Login(usage::ProviderId),
    OpenWorktree(worktrees::Worktree),
    WorktreeAction(worktrees::Worktree, bool),
    Cleanup(machines::Machine, machines::Action),
}
