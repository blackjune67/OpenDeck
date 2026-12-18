//! 앱 상태. `App`이 활성 설정의 단일 소유자다.

use super::Page;
use crate::features::market;
use crate::features::usage;
use crate::features::wide_gif;
use crate::integrations::machines;
use crate::locale;
use crate::system::controls::{self, LEVELS};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

/// 배경 조회가 채우는 데이터
pub struct Data {
    pub(crate) llms: Vec<usage::Llm>,
    pub(crate) usage_updated_at: Option<i64>,
    pub(crate) machines: Vec<machines::Machine>,
    pub(crate) market: [market::Snapshot; market::VIEWS.len()],
    /// 와이드 키 GIF. 런타임이 배경에서 불러온다.
    pub(crate) wide_gif: Option<wide_gif::Loaded>,
}

/// 함께 바뀌는 탐색 상태. 밖에서는 [`App::nav`]로 읽기만 한다.
pub struct Nav {
    pub(crate) page: Page,
    pub(crate) summary_info: bool,
    /// 요약에서 연 한도 상세의 서비스. `None`이면 직접 연 한도 비교다.
    pub(crate) limit_focus: Option<usage::ProviderId>,
    /// 홈에서 들어간 폴더: (레이아웃 페이지, 칸)
    pub(crate) folder_path: Vec<(usize, usize)>,
    pub(crate) layout_page: usize,
    /// 주식 보기
    pub(crate) view: usize,
    pub(super) market_visited: bool,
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
    pub(in crate::app) dev_armed: Option<(usize, machines::Action, Instant)>,
    pub(in crate::app) toast: Option<(String, Vec<String>, Instant)>,
    pub(in crate::app) views: super::view::Views,
}

impl App {
    pub fn new(cfg: Value) -> Self {
        Self {
            en: locale::english(&cfg),
            nav: Nav {
                page: Page::Home,
                summary_info: false,
                limit_focus: None,
                folder_path: Vec::new(),
                layout_page: 0,
                view: market::Settings::read(&cfg["market"]).current(None),
                market_visited: false,
                device_idx: 0,
            },
            bright_idx: controls::level_index(&cfg),
            extra_inputs: controls::has_extra_inputs(&cfg),
            presses: Presses::default(),
            data: Data {
                llms: vec![],
                usage_updated_at: None,
                machines: machines::configured(&cfg),
                market: Default::default(),
                wide_gif: None,
            },
            cfg,
            dev_armed: None,
            toast: None,
            views: super::view::Views::new(),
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
        // A notification replaces the wide panel, even if it expires before release.
        if self.presses.pressed.remove(&13).is_some() {
            self.presses.consumed.insert(13);
        }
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

    /// 활성 프로필이 와이드 키에 GIF를 고르면 (프로필 ID, 파일 이름)
    pub fn wide_gif_wanted(&self) -> Option<(&str, &str)> {
        let profile = controls::profile(&self.cfg);
        if profile["clock_style"] != wide_gif::STYLE {
            return None;
        }
        let file = profile["wide_gif"].as_str().unwrap_or(wide_gif::FILE);
        Some((profile["id"].as_str()?, file))
    }

    /// 활성 프로필이 고른 GIF를 불러왔으면 그 장면들. 없거나 깨졌으면 일반 시계를 쓴다.
    pub fn wide_gif(&self) -> Option<&std::sync::Arc<wide_gif::Animation>> {
        let (profile, file) = self.wide_gif_wanted()?;
        let loaded = self.data.wide_gif.as_ref()?;
        if loaded.profile != profile || loaded.file != file {
            return None;
        }
        loaded.result.as_ref().ok()
    }

    /// 선택한 기기에서 재확인을 기다리는 정리 작업
    pub fn armed_cleanup(&self) -> Option<machines::Action> {
        self.dev_armed
            .filter(|(i, _, t)| *i == self.nav.device_idx && *t > Instant::now())
            .map(|(_, a, _)| a)
    }

    /// 설정이 바뀐 뒤 앱 상태를 맞춘다. 기기에 보낼 새 밝기가 있으면 돌려준다.
    pub fn apply_config(&mut self, previous: &Value) -> Option<u8> {
        self.reconcile_view(previous);
        if previous["market"] != self.cfg["market"] {
            let before = market::Settings::read(&previous["market"]);
            let after = market::Settings::read(&self.cfg["market"]);
            let view = self.nav.view;
            self.nav.view = after.current(self.nav.market_visited.then_some(view));
            if self.nav.page == Page::Stocks
                && (view != self.nav.view
                    || before.changed(&after, view)
                    || before.views != after.views)
            {
                self.cancel_presses();
            }
            if self.nav.page == Page::Stocks && after.enabled {
                self.nav.market_visited = true;
            }
            for (id, snapshot) in self.data.market.iter_mut().enumerate() {
                if before.changed(&after, id) {
                    *snapshot = Default::default();
                }
            }
        }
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
