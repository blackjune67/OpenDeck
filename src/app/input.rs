//! 기기 이벤트 해석과 페이지별 실행 의도 생성

use super::{App, Feed, Intent, Page, HOME_ITEMS};
use crate::deck::Event;
use crate::features::market;
use crate::features::usage;
use crate::integrations::machines;
use crate::system::controls::{self, Action, LEVELS};
use crate::util;
use serde_json::Value;
use std::time::{Duration, Instant};

/// 길게 누르기 기준
pub(crate) const LONG: Duration = Duration::from_millis(800);
/// 위험 작업의 재확인 시간
pub(crate) const ARM: Duration = Duration::from_secs(10);

/// 화면 키에 실제로 걸린 할당. 화면 구성과 입력이 같은 우선순위로 고른다.
pub enum Binding<'a> {
    /// 앱 실행 할당
    App(&'a Value),
    /// 동작 ID
    Action(&'a str),
}

impl App {
    /// 서비스가 다섯 열을 모두 쓰면 5번 대신 11번이 상세의 뒤로 키다.
    pub(crate) fn needs_summary_back_key(&self) -> bool {
        self.nav.page == Page::Limits
            && self.nav.limit_focus.is_some()
            && !usage::has_back_key(self.data.llms.len())
    }

    /// Applies only after explicit bindings and the fallback Home key have had priority.
    pub(crate) fn clock_visible(&self) -> bool {
        self.toast().is_none()
            && match self.nav.page {
                Page::Home | Page::Summary | Page::Machines => true,
                Page::Limits => self.nav.limit_focus.is_none(),
                Page::Stocks | Page::MachineDetail => false,
            }
            && self.display_binding(13).is_none()
            && self.fallback_home() != Some(13)
    }

    pub(crate) fn wide_pressed(&self) -> bool {
        self.presses.pressed.contains_key(&13) || self.presses.consumed.contains(&13)
    }

    fn wide_hold_goes_up(&self) -> bool {
        self.clock_visible() || (self.nav.page == Page::Stocks && self.toast().is_none())
    }

    /// 기능 화면은 14칸 모두 자체 동작을 쓴다. 홈의 프로필 할당만 여기서 결정한다.
    /// 새 배치 형식(2)에서는 1–10번을 배치만 정하므로 `btn:0`–`btn:9` 할당은 보지 않는다.
    pub fn display_binding(&self, i: u8) -> Option<Binding<'_>> {
        if self.nav.page != Page::Home
            || (i < 10
                && (self.local_shortcuts() || crate::dashboard::layout_format(&self.cfg) >= 2))
        {
            return None;
        }
        let slot = format!("btn:{i}");
        let assigned = &controls::profile(&self.cfg)["assignments"][&slot];
        if assigned["type"] == "app" {
            return Some(Binding::App(assigned));
        }
        controls::assignment(&self.cfg, &slot).map(Binding::Action)
    }

    pub(in crate::app) fn cancel_presses(&mut self) {
        // Keep supporting release-only reports, but never reinterpret a known
        // press against the layout that replaced it.
        let pressed = self.presses.pressed.drain().map(|(i, _)| i);
        self.presses.consumed.extend(pressed);
    }

    /// 기기 연결이 끊기면 눌림 상태를 모두 버린다.
    pub fn release_presses(&mut self) {
        self.presses.pressed.clear();
        self.presses.consumed.clear();
    }

    /// 수동 새로고침 대상
    pub fn refreshes(&self) -> Vec<Intent> {
        let machine = if self.nav.page == Page::MachineDetail {
            Some(self.nav.device_idx)
        } else {
            None
        };
        let mut feeds = vec![Feed::Limits, Feed::Machines(machine)];
        if let Some(feed @ Feed::Market(_)) = self.page_feed() {
            feeds.push(feed);
        }
        feeds.into_iter().map(Intent::Refresh).collect()
    }

    pub fn handle(&mut self, e: Event, extra: bool) -> Vec<Intent> {
        self.extra_inputs = extra;
        let before = (
            self.nav.page,
            self.nav.layout_page,
            self.nav.folder_path.len(),
            self.nav.view,
        );
        let intents = self.dispatch(e, extra);
        if before
            != (
                self.nav.page,
                self.nav.layout_page,
                self.nav.folder_path.len(),
                self.nav.view,
            )
        {
            self.cancel_presses();
        }
        intents
    }

    fn dispatch(&mut self, e: Event, extra: bool) -> Vec<Intent> {
        if !e.encoder && e.index <= 14 && self.presses.consumed.contains(&e.index) {
            if e.action == 0 {
                self.presses.consumed.remove(&e.index);
            }
            return vec![];
        }
        if let Some(slot) = controls::decode(e, extra, &self.cfg) {
            if slot.display && self.fallback_home() == Some(e.index) {
                if slot.down {
                    self.presses.consumed.insert(e.index);
                    self.reset_home();
                }
                return vec![];
            }
            let binding = if slot.display {
                self.display_binding(e.index)
            } else {
                controls::assignment(&self.cfg, &slot.key).map(Binding::Action)
            };
            let setting = match binding {
                Some(Binding::App(assigned)) => {
                    let path = util::text(&assigned["path"]).to_owned();
                    return if slot.down {
                        self.presses.consumed.insert(e.index);
                        vec![Intent::LaunchApp(path)]
                    } else {
                        vec![]
                    };
                }
                Some(Binding::Action(a)) => Some(a.to_owned()),
                None => None,
            };
            if let Some(a) = setting {
                self.presses.pressed.remove(&e.index);
                if !slot.down {
                    return vec![];
                }
                if slot.display {
                    self.presses.consumed.insert(e.index);
                }
                return match controls::action(&a, slot.rotation) {
                    Some(action) => self.run(action),
                    None => vec![],
                };
            }
            if !slot.display {
                return vec![];
            }
        } else if e.encoder || e.index != 14 {
            return vec![];
        }
        // 이전·다음은 길게 누르기가 없으므로 누르는 순간 한 번만 처리한다.
        if matches!(e.index, 10 | 12) {
            if e.action == 0 {
                self.presses.pressed.remove(&e.index);
            } else if self
                .presses
                .pressed
                .insert(e.index, Instant::now())
                .is_none()
            {
                return self.press(e.index, Duration::ZERO);
            }
            return vec![];
        }
        if e.action == 1 {
            // A folder has no hold action. Switch before a clock tick can slip
            // between down and up, and never release into the newly opened app.
            if self.nav.page == Page::Home && e.index < 10 && self.open_folder(e.index) {
                self.presses.consumed.insert(e.index);
                return vec![];
            }
            if e.index == 13 && !self.wide_hold_goes_up() {
                self.presses.consumed.insert(e.index);
                return vec![];
            }
            self.presses
                .pressed
                .entry(e.index)
                .or_insert_with(Instant::now);
            return vec![];
        }
        if e.action != 0 {
            return vec![];
        }
        let held = self
            .presses
            .pressed
            .remove(&e.index)
            .map_or(Duration::ZERO, |t| t.elapsed());
        self.press(e.index, held)
    }

    pub(in crate::app) fn press(&mut self, i: u8, held: Duration) -> Vec<Intent> {
        match (self.nav.page, i) {
            (_, 13) if !self.wide_hold_goes_up() => vec![],
            (_, 13) if held >= LONG => self.navigate(Action::Up),
            (_, 11) if held >= LONG => {
                vec![Intent::Brightness((self.bright_idx + 1) % LEVELS.len())]
            }
            (Page::Stocks, 11 | 13) => self.step_market(1),
            (Page::Stocks, 10) if !self.paging_enabled() => self.step_market(-1),
            (Page::Stocks, 12) if !self.paging_enabled() => self.step_market(1),
            (Page::Limits, 10) if self.needs_summary_back_key() => self.navigate(Action::Up),
            (_, 11) => {
                self.reset_home();
                self.refreshes()
            }
            (Page::MachineDetail, 10) => self.go(Page::Machines),
            (Page::MachineDetail, 12) if !self.data.machines.is_empty() => {
                self.nav.device_idx = (self.nav.device_idx + 1) % self.data.machines.len();
                self.dev_armed = None;
                self.toast = None;
                self.go(Page::MachineDetail)
            }
            (_, 10) => self.step_page(-1),
            (_, 12) => self.step_page(1),
            _ => self.press_page(i, held),
        }
    }

    /// 아래 세 칸을 뺀 칸. 페이지마다 빠짐없이 정해 새 페이지를 더하면 컴파일러가 알린다.
    fn press_page(&mut self, i: u8, held: Duration) -> Vec<Intent> {
        match self.nav.page {
            Page::Home => match i {
                0..=9 => self.press_shortcut(i),
                _ => vec![],
            },
            Page::Summary | Page::Limits => self.press_service(i, held),
            Page::Machines => match i {
                0..=9 if i % 5 < 4 && ((i % 5) as usize) < self.data.machines.len() => {
                    self.nav.device_idx = (i % 5) as usize;
                    self.go(Page::MachineDetail)
                }
                _ => vec![],
            },
            Page::Stocks => {
                let settings = market::Settings::read(&self.cfg["market"]);
                let view = self.nav.view;
                let quotes = self.data.market[view].quotes.as_deref().unwrap_or_default();
                if settings.enabled
                    && market::slots(view, quotes, settings.movers_count).any(|(slot, q)| {
                        slot == usize::from(i) && !q.unavailable && !q.name.is_empty()
                    })
                {
                    vec![Intent::OpenHeatTab]
                } else {
                    vec![]
                }
            }
            Page::MachineDetail => match i {
                7..=9 => self.device_press(i, held),
                _ => vec![],
            },
        }
    }

    /// 동작 하나를 실행한다. 키 할당과 홈 배치의 동작 칸이 같은 결과를 낸다.
    fn run(&mut self, action: Action<'_>) -> Vec<Intent> {
        match action {
            Action::System(job) => vec![Intent::System(job)],
            Action::Deck(d) => vec![Intent::Brightness(
                (self.bright_idx as i32 + d).clamp(0, 3) as usize
            )],
            Action::Page(0) => self.navigate(Action::Home),
            Action::Page(p) => match Page::try_from(p) {
                Ok(p) => self.go(p),
                Err(_) => vec![],
            },
            nav @ (Action::Next(_) | Action::Up | Action::Home) => self.navigate(nav),
            Action::Refresh => self.refreshes(),
            Action::Profile(id) if controls::profile_exists(&self.cfg, id) => {
                vec![Intent::Profile(id.into())]
            }
            Action::ProfileNext => controls::next_profile(&self.cfg)
                .map(|id| vec![Intent::Profile(id.into())])
                .unwrap_or_default(),
            _ => vec![],
        }
    }

    fn open_folder(&mut self, i: u8) -> bool {
        let page = self.nav.layout_page;
        let key = &self.shortcut_page()[i as usize];
        if self.nav.folder_path.len() >= 2 || !key["pages"].is_array() || key["type"] == "app" {
            return false;
        }
        self.nav.folder_path.push((page, i as usize));
        self.nav.layout_page = 0;
        true
    }

    fn press_shortcut(&mut self, i: u8) -> Vec<Intent> {
        // Also support devices that only send a release report.
        if self.open_folder(i) {
            return vec![];
        }
        let key = &self.shortcuts()[i as usize];
        if key["type"] == "app" {
            return vec![Intent::LaunchApp(util::text(&key["path"]).into())];
        }
        // 배치 칸의 동작(이동·미디어·음량·밝기·프로필 등)은 키 할당과 같게 실행한다.
        // 형식 1의 배치에는 이동과 미디어만 들어 있어 예전과 같다.
        match controls::action(util::text(key), false) {
            Some(action) => self.run(action),
            None => HOME_ITEMS
                .iter()
                .find(|item| key == item.0)
                .map_or_else(Vec::new, |item| self.go(item.1)),
        }
    }

    /// 요약과 한도 화면의 서비스 칸. 열 규칙은 화면과 같다.
    fn press_service(&mut self, i: u8, held: Duration) -> Vec<Intent> {
        let service = self.data.llms.get(usage::column(i));
        match i {
            0..=9 if held >= LONG && service.is_some_and(|m| m.login) => {
                let service = &self.data.llms[usage::column(i)];
                let (name, id) = (service.name, service.id);
                if service.collector {
                    // 수집기는 그 컴퓨터에서 로그인해야 한다.
                    let lines = vec![
                        format!("{} 컴퓨터에서", id.as_str()),
                        format!("{} 로그인", id.as_str()),
                    ];
                    self.message(name, lines, 6);
                    vec![]
                } else {
                    vec![Intent::Login(id)]
                }
            }
            4 if self.nav.page == Page::Limits
                && self.nav.limit_focus.is_some()
                && usage::has_back_key(self.data.llms.len()) =>
            {
                self.go(Page::Summary)
            }
            0..=9 if held < LONG => {
                let Some(id) = service.map(|m| m.id) else {
                    return vec![];
                };
                let intents = self.go(Page::Limits);
                // Columns can move on refresh, e.g. when Codex is disabled.
                self.nav.limit_focus = Some(id);
                intents
            }
            _ => vec![],
        }
    }

    fn device_press(&mut self, i: u8, held: Duration) -> Vec<Intent> {
        let Some(m) = self
            .data
            .machines
            .get(self.nav.device_idx)
            .filter(|m| m.mole)
            .cloned()
        else {
            return vec![];
        };
        let action = machines::Action::ALL[(i - 7) as usize];
        if held < LONG {
            self.message(
                action.title(),
                vec![m.name, action.help().into(), "길게 2번 눌러 실행".into()],
                8,
            );
            return vec![];
        }
        let idx = self.nav.device_idx;
        if self
            .dev_armed
            .take()
            .is_some_and(|(i, a, t)| i == idx && a == action && t > Instant::now())
        {
            self.message("실행 중…", vec![m.name.clone(), action.title().into()], 900);
            return vec![Intent::Cleanup(Box::new(m), action)];
        }
        self.dev_armed = Some((idx, action, Instant::now() + ARM));
        self.message(
            "확인 필요",
            vec![
                m.name,
                action.title().into(),
                "10초 안에 길게 한 번 더".into(),
            ],
            10,
        );
        vec![]
    }
}
