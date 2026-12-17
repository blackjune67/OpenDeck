//! 앱 상태. `App`이 활성 설정의 단일 소유자다.

use super::Page;
use crate::features::usage;
use crate::integrations::{agents, machines, market, worktrees};
use crate::locale;
use crate::system::controls::{self, LEVELS};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

/// 같은 그룹을 다시 누르면 다음 세션으로 넘어가는 시간
pub(in crate::app) const REPEAT: Duration = Duration::from_secs(30);

/// 배경 조회가 채우는 데이터
pub struct Data {
    pub(crate) llms: Vec<usage::Llm>,
    pub(crate) groups: Vec<agents::Group>,
    pub(crate) worktrees: Option<Vec<worktrees::Worktree>>,
    pub(crate) machines: Vec<machines::Machine>,
    pub(crate) market: [market::Snapshot; 6],
}

/// 함께 바뀌는 탐색 상태. 밖에서는 [`App::nav`]로 읽기만 한다.
pub struct Nav {
    pub(crate) page: Page,
    /// 요약에서 연 한도 상세의 서비스. `None`이면 직접 연 한도 비교다.
    pub(crate) limit_focus: Option<usage::ProviderId>,
    /// 홈에서 들어간 폴더: (레이아웃 페이지, 칸)
    pub(crate) folder_path: Vec<(usize, usize)>,
    pub(crate) layout_page: usize,
    /// 주식 보기
    pub(crate) view: usize,
    /// 머신 상세의 기기
    pub(crate) device_idx: usize,
}

/// 함께 바뀌는 눌림 상태
#[derive(Default)]
pub(in crate::app) struct Presses {
    /// 해제가 올 때까지 무시할 키
    pub(in crate::app) consumed: HashSet<u8>,
    pub(in crate::app) pressed: HashMap<u8, Instant>,
}

pub struct App {
    pub(crate) cfg: Value,
    pub(crate) data: Data,
    pub(in crate::app) en: bool,
    pub(in crate::app) nav: Nav,
    pub(in crate::app) presses: Presses,
    pub(in crate::app) extra_inputs: bool,
    pub(in crate::app) bright_idx: usize,
    pub(in crate::app) wt_armed: Option<(String, bool, Instant)>,
    pub(in crate::app) dev_armed: Option<(usize, machines::Action, Instant)>,
    pub(in crate::app) focus: Option<(String, usize, Instant)>,
    pub(in crate::app) acked: HashMap<String, u8>,
    pub(in crate::app) toast: Option<(String, Vec<String>, Instant)>,
}

impl App {
    pub fn new(cfg: Value) -> Self {
        Self {
            en: locale::english(&cfg),
            nav: Nav {
                page: Page::Home,
                limit_focus: None,
                folder_path: Vec::new(),
                layout_page: 0,
                view: 0,
                device_idx: 0,
            },
            bright_idx: controls::level_index(&cfg),
            extra_inputs: controls::model("", &cfg),
            presses: Presses::default(),
            data: Data {
                llms: vec![],
                groups: vec![],
                worktrees: None,
                machines: machines::configured(&cfg),
                market: Default::default(),
            },
            cfg,
            wt_armed: None,
            dev_armed: None,
            focus: None,
            acked: HashMap::new(),
            toast: None,
        }
    }

    pub fn nav(&self) -> &Nav {
        &self.nav
    }

    pub fn en(&self) -> bool {
        self.en
    }

    pub fn bright_idx(&self) -> usize {
        self.bright_idx
    }

    /// 기기 없이 한 화면을 그릴 때 쓴다. 갱신 요청이나 알림 정리는 하지 않는다.
    pub fn preview(&mut self, page: Page, view: usize) {
        self.nav.page = page;
        self.nav.view = view;
    }

    pub fn set_extra_inputs(&mut self, extra: bool) {
        self.extra_inputs = extra;
    }

    /// 밝기 단계를 바꾸고, 저장할 설정이 바뀌었으면 `true`
    pub fn set_brightness(&mut self, i: usize) -> bool {
        self.bright_idx = i;
        if self.cfg["device_brightness"] == LEVELS[i] {
            return false;
        }
        self.cfg["device_brightness"] = json!(LEVELS[i]);
        true
    }

    pub(crate) fn message(&mut self, title: impl Into<String>, lines: Vec<String>, seconds: u64) {
        self.toast = Some((
            title.into(),
            lines,
            Instant::now() + Duration::from_secs(seconds),
        ));
    }

    /// 아직 표시 중인 알림
    pub fn toast(&self) -> Option<(&str, &[String])> {
        self.toast
            .as_ref()
            .filter(|(_, _, t)| *t > Instant::now())
            .map(|(title, lines, _)| (title.as_str(), lines.as_slice()))
    }

    /// 만료된 알림을 지우고, 지웠으면 `true`
    pub fn expire_toast(&mut self) -> bool {
        if self
            .toast
            .as_ref()
            .is_some_and(|(_, _, t)| *t <= Instant::now())
        {
            self.toast = None;
            return true;
        }
        false
    }

    /// 재확인을 기다리는 워크트리: (경로, 삭제 여부)
    pub fn armed_worktree(&self) -> Option<(&str, bool)> {
        self.wt_armed
            .as_ref()
            .filter(|(_, _, t)| *t > Instant::now())
            .map(|(p, b, _)| (p.as_str(), *b))
    }

    /// 선택한 기기에서 재확인을 기다리는 정리 작업
    pub fn armed_cleanup(&self) -> Option<machines::Action> {
        self.dev_armed
            .filter(|(i, _, t)| *i == self.nav.device_idx && *t > Instant::now())
            .map(|(_, a, _)| a)
    }

    pub fn acked(&self) -> HashSet<String> {
        self.acked.keys().cloned().collect()
    }

    /// 설정이 바뀐 뒤 앱 상태를 맞춘다. 기기에 보낼 새 밝기가 있으면 돌려준다.
    pub fn apply_config(&mut self, previous: &Value) -> Option<u8> {
        self.reconcile_view(previous);
        if previous["ui_lang"] != self.cfg["ui_lang"] {
            self.en = locale::english(&self.cfg);
        }
        let mut brightness = None;
        let level = controls::level_index(&self.cfg);
        if level != self.bright_idx {
            self.bright_idx = level;
            brightness = Some(LEVELS[level]);
        }
        if self.cfg["machines"] != previous["machines"] {
            self.data.machines = machines::configured(&self.cfg);
            self.nav.device_idx = 0;
            self.dev_armed = None;
        }
        brightness
    }
}
