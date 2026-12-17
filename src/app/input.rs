//! 기기 이벤트 해석과 페이지별 실행 의도 생성

use super::{state::REPEAT, App, Feed, Intent, Page, HOME_ITEMS};
use crate::deck::Event;
use crate::features::usage;
use crate::integrations::{machines, market};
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
    /// 화면 키 `i`의 할당: 앱 할당이 먼저고, 기능 화면의 레이아웃 이동 키, 프로필 할당 순이다.
    /// 폴더나 둘째 홈에서는 위 열 칸이 레이아웃 칸이므로 할당이 없다.
    pub fn display_binding(&self, i: u8) -> Option<Binding<'_>> {
        if self.local_shortcuts() && i < 10 {
            return None;
        }
        let slot = format!("btn:{i}");
        let assigned = &controls::profile(&self.cfg)["assignments"][&slot];
        let navigation = self.feature_navigation(i);
        if assigned["type"] == "app" && navigation.is_none() {
            return Some(Binding::App(assigned));
        }
        navigation
            .or_else(|| controls::assignment(&self.cfg, &slot))
            .map(Binding::Action)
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
        let mut feeds = vec![Feed::Limits, Feed::Agents, Feed::Machines(machine)];
        if matches!(self.nav.page, Page::Agents | Page::Worktrees) {
            feeds.push(Feed::Worktrees);
        }
        if self.nav.page == Page::Stocks {
            feeds.push(Feed::Market(self.nav.view));
        }
        feeds.into_iter().map(Intent::Refresh).collect()
    }

    pub fn handle(&mut self, e: Event, extra: bool) -> Vec<Intent> {
        self.extra_inputs = extra;
        let before = (
            self.nav.page,
            self.nav.layout_page,
            self.nav.folder_path.len(),
        );
        let intents = self.dispatch(e, extra);
        if before
            != (
                self.nav.page,
                self.nav.layout_page,
                self.nav.folder_path.len(),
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
                    Some(Action::System(job)) => vec![Intent::System(job)],
                    Some(Action::Deck(d)) => vec![Intent::Brightness(
                        (self.bright_idx as i32 + d).clamp(0, 3) as usize,
                    )],
                    Some(Action::Page(0)) => self.navigate(Action::Home),
                    Some(Action::Page(p)) => match Page::try_from(p) {
                        Ok(p) => self.go(p),
                        Err(_) => vec![],
                    },
                    Some(nav @ (Action::Next(_) | Action::Up | Action::Home)) => self.navigate(nav),
                    Some(Action::Refresh) => self.refreshes(),
                    Some(Action::Profile(id)) if controls::profile_exists(&self.cfg, id) => {
                        vec![Intent::Profile(id.into())]
                    }
                    _ => vec![],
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
            (_, 11) if held >= LONG => {
                vec![Intent::Brightness((self.bright_idx + 1) % LEVELS.len())]
            }
            (Page::Stocks, 11) => {
                self.nav.view = (self.nav.view + 1) % market::VIEWS.len();
                self.data.market[self.nav.view].quotes = None;
                vec![Intent::Refresh(Feed::Market(self.nav.view))]
            }
            (_, 11) => {
                self.reset_home();
                self.refreshes()
            }
            (Page::Worktrees, 10) => self.go(Page::Agents),
            (Page::Worktrees, 12) | (Page::MachineDetail, 10) => self.go(Page::Machines),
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
            Page::Agents => match i {
                0..=9 => self.focus_group(i as usize),
                13.. => self.go(Page::Worktrees),
                _ => vec![],
            },
            Page::Machines => match i {
                0..=9 if i % 5 < 4 && ((i % 5) as usize) < self.data.machines.len() => {
                    self.nav.device_idx = (i % 5) as usize;
                    self.go(Page::MachineDetail)
                }
                _ => vec![],
            },
            Page::Stocks => match i {
                0..=9 => vec![Intent::OpenHeatTab],
                _ => vec![],
            },
            Page::Worktrees => match i {
                0..=9 => self.worktree_press(i, held),
                _ => vec![],
            },
            Page::MachineDetail => match i {
                7..=9 => self.device_press(i, held),
                _ => vec![],
            },
        }
    }

    fn press_shortcut(&mut self, i: u8) -> Vec<Intent> {
        let key = &self.shortcuts()[i as usize];
        if key["type"] == "app" {
            return vec![Intent::LaunchApp(util::text(&key["path"]).into())];
        }
        if key["pages"].is_array() && self.nav.folder_path.len() < 2 {
            self.nav
                .folder_path
                .push((self.nav.layout_page, i as usize));
            self.nav.layout_page = 0;
            return vec![];
        }
        match controls::action(util::text(key), false) {
            Some(nav @ (Action::Next(_) | Action::Up | Action::Home)) => self.navigate(nav),
            Some(Action::System(job @ controls::Job::Media(_))) => {
                vec![Intent::System(job)]
            }
            _ => HOME_ITEMS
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

    fn focus_group(&mut self, i: usize) -> Vec<Intent> {
        let Some(g) = self.data.groups.get(i) else {
            return vec![];
        };
        let step = self
            .focus
            .as_ref()
            .filter(|(name, _, at)| *name == g.name && at.elapsed() < REPEAT)
            .map_or(0, |(_, n, _)| n + 1);
        let s = g.target(step);
        self.focus = Some((g.name.clone(), step, Instant::now()));
        for s in g.sessions.iter().filter(|s| s.priority() < 2) {
            self.acked.insert(s.id(), s.priority());
        }
        vec![Intent::Focus(s)]
    }

    fn worktree_press(&mut self, i: u8, held: Duration) -> Vec<Intent> {
        let Some(w) = self
            .data
            .worktrees
            .as_ref()
            .and_then(|items| items.get(i as usize))
            .cloned()
        else {
            return vec![];
        };
        if held >= LONG {
            self.wt_armed = None;
            return vec![Intent::OpenWorktree(w)];
        }
        if let Some((_, remove, _)) = self
            .wt_armed
            .take()
            .filter(|(p, _, deadline)| *p == w.path && *deadline > Instant::now())
        {
            self.message("실행 중…", vec![w.path.clone()], 30);
            return vec![Intent::WorktreeAction(w, remove)];
        }
        let remove = w.can_remove();
        self.wt_armed = Some((w.path.clone(), remove, Instant::now() + ARM));
        let what = if remove {
            "워크트리 삭제 (브랜치는 유지)"
        } else {
            "리드 에이전트에게 정리 요청 전송"
        };
        self.message(
            "확인 필요",
            vec![w.path, what.into(), "10초 안에 한 번 더 누르면 실행".into()],
            10,
        );
        vec![]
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
            return vec![Intent::Cleanup(m, action)];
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
