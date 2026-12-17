mod dashboard;
mod deck;
mod integrations;
mod locale;
mod system;
mod util;

use integrations::{agents, claude_statusline, limits, machines, market, worktrees};
use system::{apps, controls, screen};

use anyhow::{bail, Context, Result};
use controls::{Action, LEVELS};
use deck::{blank, tile, Align, Device, Event, Tiles, Wide, DIM};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};

const LONG: Duration = Duration::from_millis(800);
const ARM: Duration = Duration::from_secs(10);
const REPEAT: Duration = Duration::from_secs(30);
const PAGES: [u8; 5] = [1, 2, 3, 4, 6];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Feed {
    Limits,
    Agents,
    Machines(Option<usize>),
    Market(usize),
    Worktrees,
}
impl Feed {
    fn config_changed(self, before: &Value, after: &Value) -> bool {
        let keys: &[&str] = match self {
            Self::Limits => &["agy", "codex"],
            Self::Agents => &["hooks"],
            Self::Machines(_) => &["machines", "external_drives"],
            Self::Market(_) => &["market"],
            Self::Worktrees => &["studio"],
        };
        keys.iter().any(|&key| before[key] != after[key])
    }
}
enum Update {
    Collected(Feed, Value, Box<Update>),
    Limits(Vec<limits::Llm>),
    Agents(Vec<agents::Group>),
    Machines(Option<usize>, Vec<machines::Machine>),
    Market(usize, market::Snapshot),
    Worktrees(Option<Vec<worktrees::Worktree>>),
    Toast(String, Vec<String>),
    Cleanup(Box<machines::Machine>, machines::Action, bool, String),
    WorktreeAction(bool, bool, String),
    Dry(String),
}
struct Data {
    llms: Vec<limits::Llm>,
    groups: Vec<agents::Group>,
    worktrees: Option<Vec<worktrees::Worktree>>,
    machines: Vec<machines::Machine>,
    market: [market::Snapshot; 6],
}
enum Intent {
    LaunchApp(String),
    Refresh(Feed),
    Brightness(usize),
    System(controls::Job),
    Profile(String),
    OpenHeatTab,
    Focus(agents::Session),
    AgyLogin,
    OpenWorktree(worktrees::Worktree),
    WorktreeAction(worktrees::Worktree, bool),
    Cleanup(machines::Machine, machines::Action),
}
struct App {
    cfg: Value,
    en: bool,
    page: u8,
    folder_path: Vec<(usize, usize)>,
    layout_page: usize,
    view: usize,
    device_idx: usize,
    bright_idx: usize,
    extra_inputs: bool,
    consumed: HashSet<u8>,
    pressed: HashMap<u8, Instant>,
    data: Data,
    wt_armed: Option<(String, bool, Instant)>,
    dev_armed: Option<(usize, machines::Action, Instant)>,
    focus: Option<(String, usize, Instant)>,
    acked: HashMap<String, u8>,
    toast: Option<(String, Vec<String>, Instant)>,
    dry_running: HashSet<String>,
}
impl App {
    fn new(cfg: Value) -> Self {
        Self {
            en: locale::english(&cfg),
            page: 0,
            folder_path: Vec::new(),
            layout_page: 0,
            view: 0,
            device_idx: 0,
            bright_idx: controls::level_index(&cfg),
            extra_inputs: controls::model("", &cfg),
            consumed: HashSet::new(),
            pressed: HashMap::new(),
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
            dry_running: HashSet::new(),
        }
    }
    fn page_feed(&self) -> Option<Feed> {
        match self.page {
            6 => Some(Feed::Market(self.view)),
            3 | 16 => Some(Feed::Worktrees),
            17 => Some(Feed::Machines(Some(self.device_idx))),
            _ => None,
        }
    }
    fn go(&mut self, p: u8) -> Vec<Intent> {
        if !matches!(p, 0 | 1 | 2 | 3 | 4 | 6 | 16 | 17) {
            return vec![];
        }
        if self.page != p {
            self.toast = None;
            self.wt_armed = None;
            self.dev_armed = None;
        }
        self.page = p;
        self.page_feed().map(Intent::Refresh).into_iter().collect()
    }
    fn layout_pages(&self) -> &Value {
        let mut pages = &controls::profile(&self.cfg)["home_pages"];
        for &(page, slot) in &self.folder_path {
            pages = &pages[page][slot]["pages"];
        }
        pages
    }
    fn local_shortcuts(&self) -> bool {
        self.page == 0 && (!self.folder_path.is_empty() || self.layout_page != 0)
    }
    fn shortcuts(&self) -> [Value; 10] {
        let pages = self.layout_pages();
        let page = if pages.is_array() {
            &pages[self.layout_page]
        } else {
            &self.cfg["home_layout"]
        };
        std::array::from_fn(|i| {
            if page.is_array() {
                page[i].clone()
            } else {
                json!(HOME_DEFAULT[i])
            }
        })
    }
    fn cancel_presses(&mut self) {
        // Keep supporting release-only reports, but never reinterpret a known
        // press against the layout that replaced it.
        self.consumed.extend(self.pressed.drain().map(|(i, _)| i));
    }
    fn reset_home(&mut self) {
        self.cancel_presses();
        self.folder_path.clear();
        self.layout_page = 0;
        self.go(0);
    }
    fn navigate(&mut self, action: Action) -> Vec<Intent> {
        match action {
            Action::Next(d) => return self.step_page(d),
            Action::Home => self.reset_home(),
            Action::Up => match self.page {
                16 => return self.go(3),
                17 => return self.go(4),
                0 => {
                    if let Some((page, _)) = self.folder_path.pop() {
                        self.layout_page = page;
                    }
                }
                _ => return self.go(0),
            },
            _ => unreachable!(),
        }
        vec![]
    }

    // Keep navigation from the launching layout available on feature screens.
    fn feature_navigation(&self, i: u8) -> Option<&str> {
        if self.page == 0 || i >= 10 {
            return None;
        }
        if self.folder_path.is_empty()
            && self.layout_page == 0
            && controls::assignment(&self.cfg, &format!("btn:{i}")).is_some()
        {
            return None;
        }
        self.layout_pages()[self.layout_page][i as usize]
            .as_str()
            .filter(|id| matches!(*id, "up" | "home" | "page_prev" | "page_next"))
    }

    // Runtime-only escape for a layout saved with different hardware.
    // Use the same page graph as the editor, including indirect exits.
    fn fallback_home(&self) -> Option<u8> {
        let profile = controls::profile(&self.cfg);
        let display = &profile["assignments"];
        let free = |i: u8| display[format!("btn:{i}")].is_null();
        if self.page == 0 && !self.folder_path.is_empty() {
            let pages = util::list(self.layout_pages());
            let shared = dashboard::shared_navigation(profile, self.extra_inputs);
            if dashboard::reachable_exits(pages, &shared).get(self.layout_page) == Some(&false) {
                let row = &pages[self.layout_page];
                return (0..10u8)
                    .rev()
                    .find(|&i| row[i as usize] == "")
                    .or_else(|| free(13).then_some(13))
                    .or(Some(9));
            }
        }
        if self.page == 6 {
            // The default center key cycles market views instead of going Home.
            let mut shared = dashboard::shared_navigation(profile, self.extra_inputs);
            if free(11) {
                shared[1] = "";
            }
            let exit =
                |id: &str| matches!(id, "home" | "up" | "page:0" | "page_prev" | "page_next");
            if !shared.into_iter().any(exit)
                && !(0..10).any(|i| {
                    self.feature_navigation(i)
                        .or_else(|| controls::assignment(&self.cfg, &format!("btn:{i}")))
                        .is_some_and(exit)
                })
            {
                // Every unassigned quote key otherwise opens the same heatmap.
                return (0..10)
                    .rev()
                    .find(|&i| free(i))
                    .or_else(|| free(13).then_some(13))
                    .or_else(|| free(11).then_some(11));
            }
        }
        None
    }

    fn step_page(&mut self, d: i8) -> Vec<Intent> {
        let count = util::list(self.layout_pages()).len();
        if !self.folder_path.is_empty() || (self.page == 0 && count > 0) {
            self.go(0);
            // Like browser back/forward: stop at the first and last page instead of wrapping.
            self.layout_page = (self.layout_page as isize + d as isize)
                .clamp(0, count.saturating_sub(1) as isize) as usize;
            return vec![];
        }
        let p = PAGES
            .iter()
            .position(|p| *p == self.page)
            .map(|i| i as i8)
            .unwrap_or(if d > 0 { -1 } else { 0 });
        self.go(PAGES[(p + d).rem_euclid(PAGES.len() as i8) as usize])
    }
    fn message(&mut self, title: impl Into<String>, lines: Vec<String>, seconds: u64) {
        self.toast = Some((
            title.into(),
            lines,
            Instant::now() + Duration::from_secs(seconds),
        ));
    }
    fn acked(&self) -> HashSet<String> {
        self.acked.keys().cloned().collect()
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
    fn receive_agents(&mut self, mut groups: Vec<agents::Group>) {
        self.acked.retain(|id, p| {
            groups
                .iter()
                .flat_map(|g| &g.sessions)
                .any(|s| s.id() == *id && s.priority() == *p)
        });
        agents::sort(&mut groups, &self.acked());
        if self
            .focus
            .as_ref()
            .is_some_and(|(_, _, t)| t.elapsed() < REPEAT)
        {
            let names: Vec<_> = self
                .data
                .groups
                .iter()
                .take(10)
                .map(|g| g.name.as_str())
                .collect();
            groups.sort_by_key(|g| names.iter().position(|n| *n == g.name).unwrap_or(10));
        }
        self.data.groups = groups;
    }
    fn handle(&mut self, e: Event, extra: bool) -> Vec<Intent> {
        self.extra_inputs = extra;
        let before = (self.page, self.layout_page, self.folder_path.len());
        let intents = self.dispatch(e, extra);
        if before != (self.page, self.layout_page, self.folder_path.len()) {
            self.cancel_presses();
        }
        intents
    }
    fn dispatch(&mut self, e: Event, extra: bool) -> Vec<Intent> {
        if !e.encoder && e.index <= 14 && self.consumed.contains(&e.index) {
            if e.action == 0 {
                self.consumed.remove(&e.index);
            }
            return vec![];
        }
        if let Some(slot) = controls::decode(e, extra, &self.cfg) {
            let local = self.local_shortcuts() && slot.display && e.index < 10;
            if slot.display && self.fallback_home() == Some(e.index) {
                if slot.down {
                    self.consumed.insert(e.index);
                    self.reset_home();
                }
                return vec![];
            }
            let assigned = &controls::profile(&self.cfg)["assignments"][&slot.key];
            if slot.display
                && !local
                && assigned["type"] == "app"
                && self.feature_navigation(e.index).is_none()
            {
                return if slot.down {
                    self.consumed.insert(e.index);
                    vec![Intent::LaunchApp(util::text(&assigned["path"]).into())]
                } else {
                    vec![]
                };
            }
            let setting = self
                .feature_navigation(e.index)
                .filter(|_| slot.display)
                .or_else(|| controls::assignment(&self.cfg, &slot.key).filter(|_| !local))
                .map(str::to_owned);
            if let Some(a) = setting {
                self.pressed.remove(&e.index);
                if !slot.down {
                    return vec![];
                }
                if slot.display {
                    self.consumed.insert(e.index);
                }
                return match controls::action(&a, slot.rotation) {
                    Some(Action::System(job)) => vec![Intent::System(job)],
                    Some(Action::Deck(d)) => vec![Intent::Brightness(
                        (self.bright_idx as i32 + d).clamp(0, 3) as usize,
                    )],
                    Some(Action::Page(0)) => self.navigate(Action::Home),
                    Some(Action::Page(p)) => self.go(p),
                    Some(nav @ (Action::Next(_) | Action::Up | Action::Home)) => self.navigate(nav),
                    Some(Action::Refresh) => refreshes(self),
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
                self.pressed.remove(&e.index);
            } else if self.pressed.insert(e.index, Instant::now()).is_none() {
                return self.press(e.index, Duration::ZERO);
            }
            return vec![];
        }
        if e.action == 1 {
            self.pressed.entry(e.index).or_insert_with(Instant::now);
            return vec![];
        }
        if e.action != 0 {
            return vec![];
        }
        let held = self
            .pressed
            .remove(&e.index)
            .map_or(Duration::ZERO, |t| t.elapsed());
        self.press(e.index, held)
    }
    fn press(&mut self, i: u8, held: Duration) -> Vec<Intent> {
        match (self.page, i) {
            (_, 11) if held >= LONG => {
                vec![Intent::Brightness((self.bright_idx + 1) % LEVELS.len())]
            }
            (6, 11) => {
                self.view = (self.view + 1) % market::VIEWS.len();
                self.data.market[self.view].quotes = None;
                vec![Intent::Refresh(Feed::Market(self.view))]
            }
            (_, 11) => {
                self.reset_home();
                refreshes(self)
            }
            (16, 10) => self.go(3),
            (16, 12) | (17, 10) => self.go(4),
            (17, 12) if !self.data.machines.is_empty() => {
                self.device_idx = (self.device_idx + 1) % self.data.machines.len();
                self.dev_armed = None;
                self.toast = None;
                self.go(17)
            }
            (_, 10) => self.step_page(-1),
            (_, 12) => self.step_page(1),
            (0, 0..=9) => {
                let key = &self.shortcuts()[i as usize];
                if key["type"] == "app" {
                    return vec![Intent::LaunchApp(util::text(&key["path"]).into())];
                }
                if key["pages"].is_array() && self.folder_path.len() < 2 {
                    self.folder_path.push((self.layout_page, i as usize));
                    self.layout_page = 0;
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
            (1, 0..=2) | (2, 0..=9)
                if held >= LONG
                    && self
                        .data
                        .llms
                        .get((i % 5) as usize)
                        .is_some_and(|m| m.login) =>
            {
                if self.data.llms[(i % 5) as usize].collector {
                    self.message("AGY", vec!["agy 컴퓨터에서".into(), "agy 로그인".into()], 6);
                    vec![]
                } else {
                    vec![Intent::AgyLogin]
                }
            }
            (1, 8) => {
                let acked = self.acked();
                let target = self
                    .data
                    .groups
                    .iter()
                    .position(|g| g.counts(&acked)[0] > 0)
                    .or_else(|| {
                        self.data
                            .groups
                            .iter()
                            .position(|g| g.counts(&acked)[1] > 0)
                    });
                target.map_or_else(Vec::new, |i| self.focus_group(i))
            }
            (3, 0..=9) => self.focus_group(i as usize),
            (3, 13..) => self.go(16),
            (4, 0..=9) if i % 5 < 4 && ((i % 5) as usize) < self.data.machines.len() => {
                self.device_idx = (i % 5) as usize;
                self.go(17)
            }
            (6, 0..=9) => vec![Intent::OpenHeatTab],
            (16, 0..=9) => self.worktree_press(i, held),
            (17, 7..=9) => self.device_press(i, held),
            _ => vec![],
        }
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
            .get(self.device_idx)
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
        if self
            .dev_armed
            .take()
            .is_some_and(|(idx, a, t)| idx == self.device_idx && a == action && t > Instant::now())
        {
            self.message("실행 중…", vec![m.name.clone(), action.title().into()], 900);
            return vec![Intent::Cleanup(m, action)];
        }
        self.dev_armed = Some((self.device_idx, action, Instant::now() + ARM));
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
    fn render(&self, now: i64, blink: bool) -> (Tiles, Wide) {
        let (mut tiles, mut wide) = self.render_page(now, blink);
        self.overlay_inputs(&mut tiles, &mut wide);
        locale::render(&mut tiles, &mut wide, self.en);
        (tiles, wide)
    }

    fn overlay_inputs(&self, tiles: &mut Tiles, wide: &mut Wide) {
        controls::overlays(tiles, &self.cfg, self.local_shortcuts());
        for i in (if self.local_shortcuts() { 10 } else { 0 })..14 {
            let slot = format!("btn:{i}");
            let assigned = &controls::profile(&self.cfg)["assignments"][&slot];
            if assigned["type"] == "app" && self.feature_navigation(i).is_none() {
                tiles.insert(i, apps::tile(assigned, self.en));
            } else if let Some(id) = self
                .feature_navigation(i)
                .or_else(|| controls::assignment(&self.cfg, &slot))
            {
                if let Some(nav) = controls::navigation(id, self.en) {
                    if i == 13 {
                        *wide = Wide::message(&nav.sub, &[]);
                    }
                    tiles.insert(i, nav);
                } else if id == "none" {
                    tiles.insert(i, deck::Tile::default());
                }
            }
        }
        if let Some(i) = self.fallback_home() {
            let nav = controls::navigation("home", self.en).unwrap();
            if i == 13 {
                *wide = Wide::message(&nav.sub, &[]);
            }
            tiles.insert(i, nav);
        }
    }

    fn render_page(&self, now: i64, blink: bool) -> (Tiles, Wide) {
        let acked = self.acked();
        let (mut tiles, mut wide) = match self.page {
            0 => {
                let mut p = blank();
                for (i, key) in self.shortcuts().iter().enumerate() {
                    if key["type"] == "app" {
                        p.insert(i as u8, apps::tile(key, self.en));
                    } else if let Some(name) = key["name"].as_str() {
                        let mut folder = tile("", name, "", "#7aa2f7");
                        folder.folder_color =
                            Some(key["color"].as_str().unwrap_or("#7aa2f7").into());
                        folder.app_icon = key["icon"].as_str().map(str::to_owned);
                        p.insert(i as u8, folder);
                    } else if let Some(label) = controls::media_label(util::text(key), self.en) {
                        p.insert(i as u8, tile("MEDIA", label, "", "#7aa2f7"));
                    } else if let Some(nav) = controls::navigation(util::text(key), self.en) {
                        p.insert(i as u8, nav);
                    } else if let Some(&(_, _, name, sub, color)) =
                        HOME_ITEMS.iter().find(|item| key == item.0)
                    {
                        p.insert(i as u8, tile("", name, sub, color));
                    }
                }
                (p, clock(now))
            }
            1 => {
                let mut p = limits::render(&self.data.llms, now, false);
                p.insert(8, agents::summary(&self.data.groups, &acked, blink));
                (p, clock(now))
            }
            2 => (limits::render(&self.data.llms, now, true), clock(now)),
            3 => (
                agents::render(&self.data.groups, &acked, blink),
                worktrees::summary(self.data.worktrees.as_deref()),
            ),
            4 => (machines::render(&self.data.machines, &self.cfg), clock(now)),
            6 => market::render(self.view, &self.data.market[self.view]),
            16 => {
                let armed = self
                    .wt_armed
                    .as_ref()
                    .filter(|(_, _, t)| *t > Instant::now())
                    .map(|(p, b, _)| (p.as_str(), *b));
                (
                    worktrees::render(self.data.worktrees.as_deref(), armed),
                    Wide::message(
                        "워크트리",
                        &[
                            "누르기 2번: 정리 가능 → 삭제".into(),
                            "누르기 2번: 그 외 → 총괄에 정리 요청".into(),
                            "길게: Herdr 에서 열기".into(),
                        ],
                    ),
                )
            }
            17 => {
                let m = self.data.machines.get(self.device_idx);
                let armed = self
                    .dev_armed
                    .filter(|(i, _, t)| *i == self.device_idx && *t > Instant::now())
                    .map(|(_, a, _)| a);
                (
                    m.map_or_else(blank, |m| machines::detail(m, armed)),
                    Wide::message(
                        m.map_or("-", |m| m.name.as_str()),
                        &[if m.is_some_and(|m| m.mole) {
                            "아래 오른쪽: 길게 2번 = 실행 · 짧게 = 설명"
                        } else {
                            "Mole 이 설치되지 않은 기기"
                        }
                        .into()],
                    ),
                )
            }
            _ => (blank(), clock(now)),
        };
        if let Some((title, lines, _)) = self.toast.as_ref().filter(|(_, _, t)| *t > Instant::now())
        {
            wide = Wide::message(title, lines);
        }
        let brightness = format!("길게: 밝기 {}", LEVELS[self.bright_idx]);
        let total = if self.cfg["parcels"]["enabled"] == true {
            9
        } else {
            8
        };
        let (left, center, right) = match self.page {
            16 => (
                ("뒤로", "◀", "작업 현황"),
                tile("워크트리", "갱신", &brightness, DIM),
                ("다음", "▶", "머신"),
            ),
            17 => (
                ("뒤로", "◀", "머신"),
                tile("기기", "갱신", &brightness, DIM),
                ("다음", "▶", "다음 기기"),
            ),
            page => {
                let header = if page == 0 && self.layout_pages().is_array() {
                    format!(
                        "{}/{}",
                        self.layout_page + 1,
                        util::list(self.layout_pages()).len()
                    )
                } else {
                    format!("{page}/{total} 페이지")
                };
                let middle = if page == 6 {
                    tile(
                        header,
                        "보기",
                        format!("→ {}", market::LABELS[(self.view + 1) % 6]),
                        DIM,
                    )
                } else {
                    tile(header, "홈", &brightness, DIM)
                };
                (("이전", "◀", ""), middle, ("다음", "▶", ""))
            }
        };
        for (i, mut t) in [
            (10, tile(left.0, left.1, left.2, DIM)),
            (11, center),
            (12, tile(right.0, right.1, right.2, DIM)),
        ] {
            t.bg = "#24283b".into();
            tiles.insert(i, t);
        }
        (tiles, wide)
    }
}
fn clock(now: i64) -> Wide {
    let t = chrono::DateTime::from_timestamp(now, 0)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    let mut w = Wide::default();
    w.push(
        t.format("%H:%M").to_string(),
        229,
        87,
        84.,
        "#e6e9f5",
        Align::Center,
    );
    w.push(
        t.format("%m월 %d일").to_string(),
        229,
        156,
        23.,
        DIM,
        Align::Center,
    );
    w
}

fn refreshes(app: &App) -> Vec<Intent> {
    let machine = if app.page == 17 {
        Some(app.device_idx)
    } else {
        None
    };
    let mut feeds = vec![Feed::Limits, Feed::Agents, Feed::Machines(machine)];
    if matches!(app.page, 3 | 16) {
        feeds.push(Feed::Worktrees);
    }
    if app.page == 6 {
        feeds.push(Feed::Market(app.view));
    }
    feeds.into_iter().map(Intent::Refresh).collect()
}
fn load_config(path: &Path) -> Result<Value> {
    match std::fs::read(path) {
        Ok(d) => {
            let v: Value = serde_json::from_slice(&d)
                .with_context(|| format!("invalid JSON in {}", path.display()))?;
            if !v.is_object() {
                bail!("config must be a JSON object");
            }
            Ok(v)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

struct Runtime {
    home: PathBuf,
    dashboard: dashboard::Dashboard,
    deck: Option<Connection>,
    system: controls::System,
    send: Sender<Update>,
    recv: Receiver<Update>,
    pending: HashSet<Feed>,
    market: [std::sync::Arc<std::sync::Mutex<market::Market>>; 6],
    running_cleanup: HashSet<String>,
    running_worktrees: HashSet<String>,
}
impl Runtime {
    fn refresh(&mut self, app: &App, feed: Feed) {
        if matches!(feed, Feed::Market(_)) && app.cfg["market"]["enabled"] != true {
            return;
        }
        if !self.pending.insert(feed) {
            return;
        }
        let cfg = app.cfg.clone();
        let home = self.home.clone();
        let send = self.send.clone();
        let codex = self.dashboard.live.codex.clone();
        let market = if let Feed::Market(view) = feed {
            Some(self.market[view].clone())
        } else {
            None
        };
        std::thread::spawn(move || {
            let value = match feed {
                Feed::Limits => Update::Limits(limits::collect(&home, &cfg, &codex)),
                Feed::Agents => Update::Agents(agents::collect(&home, &cfg)),
                Feed::Machines(detail) => {
                    Update::Machines(detail, machines::collect(&cfg, &home, detail))
                }
                Feed::Market(v) => Update::Market(
                    v,
                    market.unwrap().lock().unwrap().refresh(v, &cfg["market"]),
                ),
                Feed::Worktrees => Update::Worktrees(worktrees::collect(&cfg)),
            };
            let _ = send.send(Update::Collected(feed, cfg, Box::new(value)));
        });
    }
    fn reload_config(&mut self, app: &mut App, previous: &Value) -> Result<()> {
        if Feed::Market(0).config_changed(previous, &app.cfg) {
            self.market = Default::default();
            app.data.market = Default::default();
        }
        if self.deck.is_some() {
            for intent in refreshes(app) {
                if let Intent::Refresh(feed) = intent {
                    if feed.config_changed(previous, &app.cfg) {
                        self.refresh(app, feed);
                    }
                }
            }
        }
        apply_config(app, previous, self.deck.as_mut())
    }
    fn dry(&self, m: machines::Machine, force: bool) {
        let send = self.send.clone();
        let home = self.home.clone();
        std::thread::spawn(move || {
            machines::dry_run(&m, &home, force);
            let _ = send.send(Update::Dry(m.name));
        });
    }
    fn apply(&mut self, app: &mut App, intent: Intent) -> Result<()> {
        let cfg = app.cfg.clone();
        match intent {
            Intent::Refresh(f) => self.refresh(app, f),
            Intent::Brightness(i) => {
                if let Some(deck) = &mut self.deck {
                    deck.output.brightness(LEVELS[i]);
                }
                app.bright_idx = i;
                if app.cfg["device_brightness"] != LEVELS[i] {
                    app.cfg["device_brightness"] = json!(LEVELS[i]);
                    if let Err(err) = self.dashboard.save(&app.cfg) {
                        eprintln!("warning: could not save brightness: {err:#}");
                    }
                }
            }
            Intent::LaunchApp(path) => {
                std::thread::spawn(move || {
                    if !apps::launch(&path) {
                        eprintln!("Cannot open app {path}");
                    }
                });
            }
            Intent::System(j) => self.system.send(j),
            Intent::Profile(id) => {
                if app.cfg["profiles"]["active"] != id {
                    let mut cfg = app.cfg.clone();
                    cfg["profiles"]["active"] = json!(id);
                    match self.dashboard.save(&cfg) {
                        Ok(()) => {
                            app.cfg = cfg;
                            app.reset_home();
                        }
                        Err(err) => eprintln!("warning: could not save active profile: {err:#}"),
                    }
                }
            }
            Intent::OpenHeatTab => {
                std::thread::spawn(market::open_heattab);
            }
            Intent::Focus(s) => {
                std::thread::spawn(move || agents::focus(&s));
            }
            Intent::AgyLogin => {
                if let Some(host) = limits::agy_host(&cfg).map(util::shell_quote) {
                    let cmd = format!(
                        r#"ssh -t -- {host} 'PATH="$HOME/.local/bin:/opt/homebrew/bin:$PATH" agy'"#
                    );
                    let cmd = cmd.replace('\\', "\\\\").replace('"', "\\\"");
                    let send = self.send.clone();
                    std::thread::spawn(move || {
                        let ok=util::osa(&format!("tell application \"Terminal\"\nactivate\ndo script \"{cmd}\"\nend tell"));
                        let lines = if ok {
                            vec!["터미널에서 로그인".into(), "끝나면 agy 종료".into()]
                        } else {
                            vec!["터미널을 못 열었어요".into()]
                        };
                        let _ = send.send(Update::Toast("AGY".into(), lines));
                    });
                }
            }
            Intent::OpenWorktree(w) => {
                let home = self.home.clone();
                std::thread::spawn(move || worktrees::open(&w, &cfg, &home));
            }
            Intent::WorktreeAction(w, remove) => {
                if !self.running_worktrees.insert(w.path.clone()) {
                    return Ok(());
                }
                let send = self.send.clone();
                let path = w.path.clone();
                std::thread::spawn(move || {
                    let (ok, message) = if remove {
                        worktrees::remove(&w, &cfg)
                    } else {
                        worktrees::ask(&w, &cfg)
                    };
                    let _ = send.send(Update::WorktreeAction(
                        ok,
                        remove,
                        format!("{path}\n{message}"),
                    ));
                });
            }
            Intent::Cleanup(m, action) => {
                if !self.running_cleanup.insert(m.name.clone()) {
                    return Ok(());
                }
                let send = self.send.clone();
                std::thread::spawn(move || {
                    let (ok, message) = machines::cleanup(&m, action);
                    let _ = send.send(Update::Cleanup(Box::new(m), action, ok, message));
                });
            }
        }
        Ok(())
    }
    fn update(&mut self, app: &mut App, result: Update) {
        let done = match result {
            Update::Collected(feed, cfg, result) => {
                if feed.config_changed(&cfg, &app.cfg) {
                    self.pending.remove(&feed);
                    if self.deck.is_some() {
                        self.refresh(app, feed);
                    }
                } else {
                    self.update(app, *result);
                }
                return;
            }
            Update::Limits(m) => {
                app.data.llms = m;
                Feed::Limits
            }
            Update::Agents(s) => {
                app.receive_agents(s);
                Feed::Agents
            }
            Update::Machines(detail, mut m) => {
                // A list refresh may finish after a detail refresh. Keep the selected host's trash data.
                for (i, current) in m.iter_mut().enumerate() {
                    if detail != Some(i) {
                        if let Some(old) = app.data.machines.get(i) {
                            current.keep_detail(old);
                        }
                    }
                }
                app.data.machines = m;
                for m in app.data.machines.iter().filter(|m| m.mole && m.dry_due()) {
                    if app.dry_running.insert(m.name.clone()) {
                        self.dry(m.clone(), false);
                    }
                }
                Feed::Machines(detail)
            }
            Update::Market(v, s) => {
                app.data.market[v] = s;
                Feed::Market(v)
            }
            Update::Worktrees(w) => {
                app.data.worktrees = w;
                Feed::Worktrees
            }
            Update::Toast(title, lines) => {
                app.message(title, lines, 8);
                return;
            }
            Update::Cleanup(m, action, ok, message) => {
                self.running_cleanup.remove(&m.name);
                app.message(
                    if ok { "완료" } else { "실패" },
                    vec![m.name.clone(), message],
                    15,
                );
                if action != machines::Action::Trash && app.dry_running.insert(m.name.clone()) {
                    self.dry(*m, true);
                }
                self.refresh(
                    app,
                    Feed::Machines(app.page_feed().and_then(|f| {
                        if let Feed::Machines(i) = f {
                            i
                        } else {
                            None
                        }
                    })),
                );
                return;
            }
            Update::WorktreeAction(ok, remove, result) => {
                let (path, message) = result.split_once('\n').unwrap_or((&result, ""));
                self.running_worktrees.remove(path);
                app.message(
                    if !ok {
                        "실패"
                    } else if remove {
                        "삭제 완료"
                    } else {
                        "정리 요청함"
                    },
                    vec![path.into(), message.into()],
                    8,
                );
                self.refresh(app, Feed::Worktrees);
                return;
            }
            Update::Dry(name) => {
                app.dry_running.remove(&name);
                for m in app.data.machines.iter_mut().filter(|m| m.name == name) {
                    m.reload_dry(&self.home);
                }
                return;
            }
        };
        self.pending.remove(&done);
    }
}

// Slots are addresses within one revision. Resolve the old folder in the new
// tree by its persistent trash/restore identity, or unique name for legacy data.
fn locate_folder(pages: &Value, old: &Value) -> Option<Vec<(usize, usize)>> {
    for (p, row) in util::list(pages).iter().enumerate() {
        for (s, key) in util::list(row).iter().enumerate() {
            if !key["pages"].is_array() {
                continue;
            }
            let matches = match old["restoreId"].as_str() {
                Some(id) => key["restoreId"] == id,
                None => key["name"] == old["name"],
            };
            if matches {
                return Some(vec![(p, s)]);
            }
            if let Some(mut child) = locate_folder(&key["pages"], old) {
                child.insert(0, (p, s));
                return Some(child);
            }
        }
    }
    None
}

fn reconcile_view(app: &mut App, previous: &Value) {
    if controls::profile(previous) != controls::profile(&app.cfg) {
        app.cancel_presses();
    }
    if previous["profiles"]["active"] != app.cfg["profiles"]["active"] {
        app.reset_home();
        return;
    }
    let home = &controls::profile(&app.cfg)["home_pages"];
    if !app.folder_path.is_empty() {
        let mut pages = &controls::profile(previous)["home_pages"];
        let mut old = None;
        let mut parent = None;
        for &(p, s) in &app.folder_path {
            parent = old.map(|folder| (folder, p));
            let folder = &pages[p][s];
            old = Some(folder);
            pages = &folder["pages"];
        }
        let old = old.expect("non-empty folder path");
        if let Some(path) = locate_folder(home, old) {
            app.folder_path = path;
        } else if let Some((path, page)) =
            parent.and_then(|(node, p)| locate_folder(home, node).map(|path| (path, p)))
        {
            app.folder_path = path;
            app.layout_page = page;
            app.go(0);
        } else {
            app.reset_home();
        }
    }
    if app.layout_page >= util::list(app.layout_pages()).len() {
        app.layout_page = 0;
    }
}

fn apply_config(app: &mut App, previous: &Value, deck: Option<&mut Connection>) -> Result<()> {
    reconcile_view(app, previous);
    if previous["ui_lang"] != app.cfg["ui_lang"] {
        app.en = locale::english(&app.cfg);
    }
    let brightness = controls::level_index(&app.cfg);
    if brightness != app.bright_idx {
        app.bright_idx = brightness;
        if let Some(deck) = deck {
            deck.output.brightness(LEVELS[brightness]);
        }
    }
    if app.cfg["machines"] != previous["machines"] {
        app.data.machines = machines::configured(&app.cfg);
        app.device_idx = 0;
        app.dev_armed = None;
    }
    Ok(())
}

struct Connection {
    input: Device,
    output: screen::Output,
}

fn connect(app: &mut App) -> Result<(Connection, String)> {
    let (input, writer) = Device::open_pair(&app.cfg)?;
    let product = input.product();
    app.extra_inputs = controls::model(&product, &app.cfg);
    let output = screen::Output::start(writer, LEVELS[app.bright_idx])?;
    app.reset_home();
    Ok((Connection { input, output }, product))
}

/// 홈 화면(0페이지) 바로 가기: (설정 이름, 가는 페이지, 제목, 설명, 색)
pub const HOME_ITEMS: [(&str, u8, &str, &str, &str); 5] = [
    ("summary", 1, "요약", "한도·작업", "#7aa2f7"),
    ("limits", 2, "한도", "LLM 상세", "#bb9af7"),
    ("agents", 3, "작업 현황", "에이전트", "#9ece6a"),
    ("machines", 4, "머신", "CPU·디스크", "#73daca"),
    ("stocks", 6, "주식", "히트맵", "#e0af68"),
];
/// 설정이 없을 때의 배치 (예전과 같은 자리)
pub const HOME_DEFAULT: [&str; 10] = [
    "summary", "limits", "agents", "machines", "", "stocks", "", "", "", "",
];

fn run_device(mut app: App, home: PathBuf, config: PathBuf) -> Result<()> {
    use std::sync::mpsc;
    let (send, recv) = channel();
    let dashboard = dashboard::Dashboard::new(config, &mut app.cfg);
    let (requests, incoming) = mpsc::sync_channel(256);
    dashboard.publish(&app, "", false);
    let _web = dashboard::web::start(&app.cfg, dashboard.live.clone(), move |request| {
        let (reply, response) = channel();
        if requests.try_send((request, reply)).is_err() {
            return dashboard::Reply::unavailable();
        }
        response
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| dashboard::Reply::unavailable())
    });
    let mut rt = Runtime {
        home,
        dashboard,
        deck: None,
        system: controls::System::new(),
        send,
        recv,
        pending: HashSet::new(),
        market: Default::default(),
        running_cleanup: HashSet::new(),
        running_worktrees: HashSet::new(),
    };
    let mut product = String::new();
    let mut retry = Instant::now();
    let mut last_connection_error = None;
    let mut refresh = Instant::now();
    let mut worktree = Instant::now();
    let mut studio = Instant::now();
    let mut machines = Instant::now();
    let mut watch_config = Instant::now();
    let mut last_tick = -1;
    let mut last_min = -1;
    let mut dirty = true;
    let start = Instant::now();

    loop {
        if rt.deck.is_none() && Instant::now() >= retry {
            retry = Instant::now() + Duration::from_secs(2);
            match connect(&mut app) {
                Ok((deck, name)) => {
                    rt.deck = Some(deck);
                    product = name;
                    last_connection_error = None;
                    dirty = true;
                    for intent in refreshes(&app) {
                        rt.apply(&mut app, intent)?;
                    }
                    rt.dashboard.publish(&app, &product, true);
                }
                Err(err) => {
                    let message = format!("{err:#}");
                    if last_connection_error.as_ref() != Some(&message) {
                        eprintln!("{message}");
                        last_connection_error = Some(message);
                    }
                }
            }
        }

        // 쌓인 웹 요청을 한 바퀴에 모두 처리한다. 한 바퀴에 하나씩이면 기기 읽기와
        // 화면 그리기 사이에 요청이 밀려 브라우저가 503 을 받는다 (아이콘 14장 + 설정 + 덱 정보).
        let mut requests_now = Vec::new();
        if rt.deck.is_none() {
            match incoming.recv_timeout(Duration::from_millis(40)) {
                Ok(request) => requests_now.push(request),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(Duration::from_millis(40))
                }
            }
        }
        while requests_now.len() < 64 {
            match incoming.try_recv() {
                Ok(request) => requests_now.push(request),
                Err(_) => break,
            }
        }
        let mut replies = Vec::new();
        let mut device_error = None;
        if !requests_now.is_empty() || watch_config.elapsed() >= Duration::from_millis(400) {
            watch_config = Instant::now();
            let mut previous = app.cfg.clone();
            if rt.dashboard.refresh(&mut app.cfg) {
                device_error = rt.reload_config(&mut app, &previous).err();
                rt.dashboard.publish(&app, &product, rt.deck.is_some());
                rt.dashboard.live.bump();
                previous = app.cfg.clone();
                dirty = true;
            }
            for (request, sender) in requests_now {
                let (result, bump) =
                    rt.dashboard
                        .api(request, &mut app, &product, rt.deck.is_some());
                replies.push((sender, result));
                let changed = previous != app.cfg;
                dirty |= changed;
                if bump {
                    device_error = rt.reload_config(&mut app, &previous).err().or(device_error);
                }
                rt.dashboard.publish(&app, &product, rt.deck.is_some());
                if bump {
                    rt.dashboard.live.bump();
                }
                if changed {
                    previous = app.cfg.clone();
                }
            }
        }
        app.extra_inputs = controls::model(&product, &app.cfg);
        if device_error.is_none() {
            if let Some(deck) = &rt.deck {
                match deck.input.events() {
                    Ok(events) => {
                        for e in events {
                            if device_error.is_some() {
                                break;
                            }
                            let extra = controls::model(&product, &app.cfg);
                            if app.cfg["debug_input"] == true || app.cfg["log_level"] == "DEBUG" {
                                let slot = controls::decode(e, extra, &app.cfg);
                                eprintln!(
                                    "input t={}ms index={} action={} slot={}",
                                    start.elapsed().as_millis(),
                                    e.index,
                                    e.action,
                                    slot.as_ref().map_or("unmapped", |s| &s.key)
                                );
                            }
                            for intent in app.handle(e, extra) {
                                if let Err(err) = rt.apply(&mut app, intent) {
                                    device_error = Some(err);
                                    break;
                                }
                            }
                            rt.dashboard.publish(&app, &product, true);
                            dirty = true;
                        }
                    }
                    Err(err) => device_error = Some(err),
                }
            }
        }
        while let Ok(update) = rt.recv.try_recv() {
            rt.update(&mut app, update);
            dirty = true;
        }
        if rt.deck.is_some() && device_error.is_none() {
            if refresh.elapsed() >= Duration::from_secs(30) {
                refresh = Instant::now();
                for intent in refreshes(&app) {
                    match intent {
                        Intent::Refresh(Feed::Worktrees | Feed::Agents) => {}
                        Intent::Refresh(Feed::Machines(_))
                            if !matches!(app.page, 4 | 17)
                                && machines.elapsed() < Duration::from_secs(60) => {}
                        Intent::Refresh(Feed::Machines(_)) => {
                            machines = Instant::now();
                            rt.apply(&mut app, intent)?;
                        }
                        _ => rt.apply(&mut app, intent)?,
                    }
                }
            }
            if studio.elapsed() >= Duration::from_secs(5) {
                studio = Instant::now();
                rt.refresh(&app, Feed::Agents);
            }
            if worktree.elapsed() >= Duration::from_secs(60) {
                worktree = Instant::now();
                rt.refresh(&app, Feed::Worktrees);
            }
            let now = util::now();
            let tick = (start.elapsed().as_millis() / 650) as i64;
            let counts = agents::totals(&app.data.groups, &app.acked());
            dirty |= (tick != last_tick && matches!(app.page, 1 | 3) && counts[0] + counts[1] > 0)
                // Recheck visible app bundles even without a press or a settings change.
                || (app.page == 0 && tick / 5 != last_tick / 5
                    && app.shortcuts().iter().any(|key| key["type"] == "app"))
                || now / 60 != last_min;
            if app
                .toast
                .as_ref()
                .is_some_and(|(_, _, t)| *t <= Instant::now())
            {
                app.toast = None;
                dirty = true;
            }
            let output = &mut rt.deck.as_mut().unwrap().output;
            if dirty {
                output.update(&app, now, tick % 2 != 0);
                dirty = false;
                last_tick = tick;
                last_min = now / 60;
            }
            match output.poll(Instant::now()) {
                Ok(Some(screen::Sent { frame, icons })) => {
                    if app.cfg["debug_input"] == true || app.cfg["log_level"] == "DEBUG" {
                        eprintln!(
                            "screen t={}ms page={} keys={} sent",
                            start.elapsed().as_millis(),
                            frame.page,
                            icons.len()
                        );
                    }
                    rt.dashboard
                        .screen
                        .publish(frame.page, frame.en, &frame.original, icons);
                }
                Ok(None) => {}
                Err(err) => device_error = Some(err),
            }
        }
        if let Some(err) = device_error {
            eprintln!("warning: deck disconnected: {err:#}");
            rt.deck = None;
            app.pressed.clear();
            app.consumed.clear();
            rt.dashboard.screen.clear();
            retry = Instant::now() + Duration::from_secs(2);
        }
        rt.dashboard.publish(&app, &product, rt.deck.is_some());
        for (sender, result) in replies {
            let _ = sender.send(result);
        }
    }
}

fn screen_keys(tiles: &Tiles) -> Vec<Value> {
    let normalize = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    (0..14).map(|i|{
        let tile=tiles.get(&i).cloned().unwrap_or_default();
        json!({"slot":format!("btn:{i}"),"header":normalize(&tile.header),"title":normalize(&tile.title),"sub":normalize(&tile.sub),"image":false})
    }).collect()
}
fn snapshot(
    mut app: App,
    page: u8,
    view: usize,
    fixture: Option<Value>,
    home: &Path,
) -> Result<()> {
    app.page = page;
    app.view = view;
    let now = fixture
        .as_ref()
        .and_then(|v| v["now"].as_i64())
        .unwrap_or_else(util::now);
    match page {
        1 | 2 => {
            app.data.llms = fixture
                .as_ref()
                .map(limits::fixtures)
                .unwrap_or_else(|| limits::collect(home, &app.cfg, &limits::CodexUsage::default()));
            if page == 1 && fixture.is_none() {
                app.data.groups = agents::collect(home, &app.cfg);
            }
        }
        3 => app.data.groups = agents::collect(home, &app.cfg),
        4 | 17 => app.data.machines = machines::collect(&app.cfg, home, (page == 17).then_some(0)),
        6 => {
            app.data.market[view] = if let Some(v) = fixture {
                serde_json::from_value(v)?
            } else {
                market::Market::default().refresh(view, &app.cfg["market"])
            }
        }
        16 => app.data.worktrees = worktrees::collect(&app.cfg),
        _ => {}
    }
    let (tiles, wide) = app.render(now, false);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"keys":screen_keys(&tiles),"wide":wide}))?
    );
    Ok(())
}
fn main_result() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1
        && (args[0] == "--claude-statusline" || args[0] == "--claude-statusline-pass")
    {
        let home = PathBuf::from(std::env::var_os("HOME").context("HOME is unavailable")?);
        return claude_statusline::run(home, args[0] == "--claude-statusline-pass");
    }
    let mut args = args.iter();
    let mut config = PathBuf::from("config.json");
    let mut page = None;
    let mut view = None;
    let mut fixture = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") => {
                println!(
                    "agentdeck [--config PATH] [--snapshot PAGE [--view VIEW] [--fixture PATH]]\n\
                     agentdeck --claude-statusline"
                );
                return Ok(());
            }
            Some("--config") => {
                config = PathBuf::from(args.next().context("--config requires a path")?)
            }
            Some("--snapshot") => {
                page = Some(
                    args.next()
                        .and_then(|p| p.to_str())
                        .and_then(|p| p.parse::<u8>().ok())
                        .filter(|p| matches!(p, 0 | 1 | 2 | 3 | 4 | 6 | 16 | 17))
                        .context("invalid snapshot page")?,
                )
            }
            Some("--view") => {
                view = Some(
                    args.next()
                        .and_then(|v| v.to_str())
                        .and_then(|v| market::VIEWS.iter().position(|s| *s == v))
                        .context("invalid market view")?,
                )
            }
            Some("--fixture") => {
                fixture = Some(PathBuf::from(
                    args.next().context("--fixture requires a path")?,
                ))
            }
            _ => bail!("unknown argument {}", arg.to_string_lossy()),
        }
    }
    if view.is_some() && page != Some(6) {
        bail!("--view requires --snapshot 6");
    }
    if fixture.is_some() && !matches!(page, Some(1 | 2 | 6)) {
        bail!("--fixture requires snapshot page 1, 2, or 6");
    }
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is unavailable")?);
    let cfg = load_config(&config)?;
    let app = App::new(cfg);
    if let Some(page) = page {
        let data = fixture
            .map(|p| -> Result<Value> { Ok(serde_json::from_slice(&std::fs::read(p)?)?) })
            .transpose()?;
        snapshot(app, page, view.unwrap_or_default(), data, &home)
    } else {
        run_device(app, home, config)
    }
}
fn main() {
    if let Err(err) = main_result() {
        eprintln!(
            "{}",
            format!("{err:#}")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        );
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(index: u8, action: u8) -> Event {
        Event {
            index,
            action,
            encoder: false,
        }
    }

    fn folder_app() -> App {
        let blank = json!(vec![""; 10]);
        let mut pages = json!([blank]);
        pages[0][0] = json!({"name":"Tools","pages":[blank]});
        pages[0][0]["pages"][0][0] = json!("stocks");
        App::new(json!({"ui_lang":"en","profiles":{"active":"A","items":[
            {"id":"A","home_pages":pages,"assignments":{"btn:10":"volume_down","btn:12":"volume_up"},
             "physical":{"knob:0:press":"profile:B"}},
            {"id":"B","home_pages":[["media_next","","","","","","","","",""]]}
        ]}}))
    }

    #[test]
    fn model_fallback_is_visible_local_and_only_for_unreachable_pages() {
        let mut app = folder_app();
        let profile = &mut app.cfg["profiles"]["items"][0];
        profile["assignments"]["btn:11"] = json!("none");
        profile["physical"]["knob:0:press"] = json!("home");
        let saved = app.cfg.clone();
        app.press(0, Duration::ZERO);
        app.extra_inputs = true;
        assert_eq!(app.fallback_home(), None);
        app.extra_inputs = false;
        assert_eq!(app.render(0, false).0[&9].sub, "Home");
        assert!(app.render(0, false).0[&11].title.is_empty());
        for action in [1, 0] {
            assert!(app.handle(button(9, action), false).is_empty());
        }
        assert!(app.folder_path.is_empty());
        assert_eq!(app.cfg, saved);
        let pages = &mut app.cfg["profiles"]["items"][0]["home_pages"][0][0]["pages"];
        pages[0][1] = json!("page_next");
        pages
            .as_array_mut()
            .unwrap()
            .push(json!(["up", "", "", "", "", "", "", "", "", ""]));
        app.press(0, Duration::ZERO);
        assert_eq!(app.fallback_home(), None);
    }

    #[test]
    fn market_retains_view_switching_and_has_an_escape() {
        let mut app = folder_app();
        app.press(0, Duration::ZERO);
        app.press(0, Duration::ZERO);
        assert_eq!(app.render(0, false).0[&9].sub, "Home");
        app.handle(button(11, 1), false);
        assert!(matches!(
            app.handle(button(11, 0), false).as_slice(),
            [Intent::Refresh(Feed::Market(1))]
        ));
        for action in [1, 0] {
            app.handle(button(9, action), false);
        }
        assert_eq!(app.page, 0);
        assert!(app.folder_path.is_empty());
        app.cfg["profiles"]["items"][0]["assignments"]["btn:10"] = json!("up");
        app.go(6);
        assert_eq!(app.fallback_home(), None);
    }

    #[test]
    fn held_key_cannot_trigger_new_profile_or_page() {
        for hardware in [false, true] {
            let mut app = folder_app();
            app.press(0, Duration::ZERO);
            app.handle(button(0, 1), hardware);
            let old = app.cfg.clone();
            if hardware {
                assert!(
                    matches!(app.handle(Event {index:17, encoder:true, action:1},true).as_slice(),
                    [Intent::Profile(id)] if id == "B")
                );
            }
            app.cfg["profiles"]["active"] = json!("B");
            if hardware {
                app.reset_home();
            } else {
                reconcile_view(&mut app, &old);
            }
            assert!(app.handle(button(0, 0), hardware).is_empty());
            app.handle(button(0, 1), hardware);
            assert!(matches!(
                app.handle(button(0, 0), hardware).as_slice(),
                [Intent::System(controls::Job::Media(17))]
            ));
        }
        let mut app = folder_app();
        app.handle(button(0, 1), false);
        app.cfg["profiles"]["items"][0]["assignments"]["btn:12"] = json!("page:6");
        app.handle(button(12, 1), false);
        assert!(app.handle(button(0, 0), false).is_empty());
    }

    #[test]
    fn disabled_root_folder_is_blank_and_inert() {
        let mut app = folder_app();
        app.cfg["profiles"]["items"][0]["assignments"]["btn:0"] = json!("none");
        assert_eq!(app.render(0, false).0[&0], deck::Tile::default());
        for action in [1, 0] {
            assert!(app.handle(button(0, action), false).is_empty());
        }
        assert!(app.folder_path.is_empty());
    }

    #[test]
    fn folder_sync_tracks_identity_across_saves_and_falls_back_one_level() {
        let blank = json!(vec![""; 10]);
        let mut home = json!([blank, blank]);
        home[0][0] = json!({"name":"개발","pages":[blank,blank]});
        home[0][0]["pages"][1][4] =
            json!({"name":"프론트엔드","restoreId":"child","pages":[blank,blank]});
        let mut app = App::new(
            json!({"ui_lang":"en","profiles":{"active":"A","items":[{"id":"A","home_pages":home}]}}),
        );
        for slot in [0, 12, 4, 12] {
            app.press(slot, Duration::ZERO);
        }
        let save = |app: &mut App, pages: &Value| {
            let previous = app.cfg.clone();
            app.cfg["profiles"]["items"][0]["home_pages"] = pages.clone();
            apply_config(app, &previous, None).unwrap();
        };
        // Legacy parent moves and its former address remains occupied.
        home[1][3] = home[0][0].take();
        home[0][0] = json!({"name":"other","pages":[blank]});
        home[1][3]["pages"][1][4]["name"] = json!("머신");
        save(&mut app, &home);
        assert_eq!(app.folder_path, [(1, 3), (1, 4)]);
        assert_eq!(app.layout_page, 1);
        app.go(1);
        home[1][3]["pages"][1][4]["restoreId"] = json!("replacement");
        save(&mut app, &home);
        assert_eq!(app.folder_path, [(1, 3)]);
        assert_eq!((app.page, app.layout_page), (0, 1));
        assert_eq!(app.render(0, false).0[&4].title, "머신");
        home[1][3] = json!("");
        save(&mut app, &home);
        assert!(app.folder_path.is_empty());
        assert_eq!((app.page, app.layout_page), (0, 0));
    }

    #[test]
    fn navigation_all_display_keys_physical_buttons_and_knob_presses() {
        for action in ["page_prev", "page_next", "up", "home"] {
            for index in (0..14).chain(15..20) {
                let blank = json!(vec![""; 10]);
                let mut pages = json!([blank, blank]);
                pages[1][0] = json!({"name":"parent","pages":[blank,blank]});
                pages[1][0]["pages"][1][0] = json!({"name":"child","pages":[blank,blank,blank]});
                let mut profile =
                    json!({"id":"A","home_pages":pages,"assignments":{},"physical":{}});
                match index {
                    0..=9 => {
                        profile["home_pages"][1][0]["pages"][1][0]["pages"][0][index as usize] =
                            json!(action)
                    }
                    10..=13 => profile["assignments"][format!("btn:{index}")] = json!(action),
                    15..=16 => profile["physical"][format!("phys:{}", index - 15)] = json!(action),
                    _ => profile["physical"][format!("knob:{}:press", index - 17)] = json!(action),
                }
                let mut app =
                    App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[profile]}}));
                for _ in 0..2 {
                    app.step_page(1);
                    app.press(0, Duration::ZERO);
                }
                let tap = |app: &mut App| {
                    for action in [1, 0] {
                        app.handle(
                            Event {
                                index,
                                encoder: index >= 17,
                                action,
                            },
                            true,
                        );
                    }
                };
                if index < 14 {
                    assert_eq!(
                        app.render(1700000000, false).0[&index].sub,
                        controls::navigation(action, false).unwrap().sub
                    );
                }
                if action == "up" {
                    app.go(1);
                    tap(&mut app);
                    assert_eq!(
                        (app.page, app.folder_path.len(), app.layout_page),
                        (0, 2, 0)
                    );
                }
                tap(&mut app);
                let expected = match action {
                    "page_prev" => (2, 0),
                    "page_next" => (2, 1),
                    "up" => (1, 1),
                    _ => (0, 0),
                };
                assert_eq!(
                    (app.folder_path.len(), app.layout_page),
                    expected,
                    "{index} {action}"
                );
            }
        }
    }

    #[test]
    fn navigation_bottom_keys_accept_apps_in_place_of_paging() {
        for index in [10, 12] {
            let key = json!({"type":"app","name":"Example","path":"/Applications/Example.app","icon":"","fallback":true});
            let mut app = App::new(
                json!({"profiles":{"active":"A","items":[{"id":"A","assignments":{format!("btn:{index}"):key}}]}}),
            );
            assert_eq!(app.render(1700000000, false).0[&index].title, "Example");
            assert!(
                matches!(app.handle(Event{index,action:1,encoder:false},false).as_slice(),[Intent::LaunchApp(path)] if path == "/Applications/Example.app")
            );
            assert!(app
                .handle(
                    Event {
                        index,
                        action: 0,
                        encoder: false
                    },
                    false
                )
                .is_empty());
        }
    }

    #[test]
    fn quick_setup_folder_keys_render_and_dispatch() {
        let blank = json!(vec![""; 10]);
        let mut pages = json!([blank]);
        pages[0][0] = json!({"name":"미디어","pages":[[
            "media_previous","media_play_pause","media_next",
            {"type":"app","path":"/Applications/Chosen.app","name":"Chosen"},
            "summary","agents","machines","stocks","","up"
        ]]});
        let mut app = App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[
            {"id":"A","home_pages":pages}
        ]}}));
        app.press(0, Duration::ZERO);
        let tiles = app.render(1700000000, false).0;
        for (i, label, code) in [
            (0, "이전 곡", 18),
            (1, "재생/일시정지", 16),
            (2, "다음 곡", 17),
        ] {
            assert_eq!(tiles[&i].title, label);
            assert!(matches!(app.press(i,Duration::ZERO).as_slice(),
                [Intent::System(controls::Job::Media(k))] if *k == code));
        }
        assert!(matches!(app.press(3,Duration::ZERO).as_slice(),
            [Intent::LaunchApp(path)] if path == "/Applications/Chosen.app"));
        for (i, page) in [(4, 1), (5, 3), (6, 4), (7, 6)] {
            app.press(i, Duration::ZERO);
            assert_eq!(app.page, page);
            app.navigate(Action::Up);
        }
    }

    #[test]
    fn folder_keys_render_and_dispatch_only_the_selected_profile() {
        let blank = json!(vec![""; 10]);
        let mut pages = json!([blank, blank]);
        pages[1][2] = json!({"name":"개발","pages":[blank]});
        pages[1][2]["pages"][0][2] = json!({"name":"프론트엔드","pages":[blank]});
        pages[1][2]["pages"][0][2]["pages"][0][2] = json!("machines");
        let mut app = App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[
            {"id":"A","home_pages":pages,"assignments":{"btn:2":"page:3"}},
            {"id":"B","home_pages":[blank]}
        ]}}));
        app.step_page(1);
        for title in ["개발", "프론트엔드", "머신"] {
            assert_eq!(app.render(1700000000, false).0[&2].title, title);
            for action in [1, 0] {
                app.handle(
                    Event {
                        index: 2,
                        encoder: false,
                        action,
                    },
                    false,
                );
            }
        }
        assert_eq!(app.page, 4);
        let previous = app.cfg.clone();
        app.cfg["profiles"]["active"] = json!("B");
        apply_config(&mut app, &previous, None).unwrap();
        assert_eq!((app.page, app.layout_page), (0, 0));
        assert!(app.folder_path.is_empty());
        assert!(app
            .render(1700000000, false)
            .0
            .get(&2)
            .is_none_or(|tile| tile.title.is_empty()));
    }

    #[test]
    fn home_layout_moves_tiles_and_presses() {
        let mut app = App::new(json!({"ui_lang":"ko"}));
        let (tiles, _) = app.render(1700000000, false);
        assert_eq!(tiles[&0].title, "요약");
        assert_eq!(tiles[&5].title, "주식");
        app.cfg["home_layout"] = json!(["stocks", "", "summary", "nope"]);
        let (tiles, _) = app.render(1700000000, false);
        assert_eq!(tiles[&0].title, "주식");
        assert_eq!(tiles[&2].title, "요약");
        assert!(!tiles.contains_key(&1) || tiles[&1].title.is_empty());
        assert!(!tiles.contains_key(&5) || tiles[&5].title.is_empty());
        app.press(0, Duration::ZERO);
        assert_eq!(app.page, 6);
        app.go(0);
        app.press(2, Duration::ZERO);
        assert_eq!(app.page, 1);
        app.go(0);
        app.press(3, Duration::ZERO); // 모르는 이름 = 빈 칸: 그대로 홈
        assert_eq!(app.page, 0);
    }

    #[test]
    fn page_six_tile_actions_and_center_wrap() {
        let mut app = App::new(json!({"ui_lang":"ko","market":{"enabled":true}}));
        assert!(matches!(
            app.go(6).as_slice(),
            [Intent::Refresh(Feed::Market(0))]
        ));
        for view in 0..6 {
            for i in 0..10 {
                assert!(matches!(
                    app.press(i, Duration::ZERO).as_slice(),
                    [Intent::OpenHeatTab]
                ));
            }
            let (tiles, _) = app.render(1700000000, false);
            assert_eq!(
                tiles[&11].sub,
                format!("→ {}", market::LABELS[(view + 1) % 6])
            );
            assert!(
                matches!(app.press(11,Duration::ZERO).as_slice(),[Intent::Refresh(Feed::Market(v))] if *v==(view+1)%6)
            );
        }
        assert!(matches!(
            app.press(11, LONG).as_slice(),
            [Intent::Brightness(3)]
        ));
        assert_eq!(app.view, 0);
    }

    #[test]
    fn physical_button_rotation_and_assigned_display_do_not_run_page_action() {
        let mut app = App::new(json!({"ui_lang":"ko","input_actions":{
            "btn:11":"volume_up","btn:0":"none","knob:1:left":"brightness_down","phys:1":"media_play_pause"
        }}));
        app.go(6);
        let ev = |index, encoder, action| Event {
            index,
            encoder,
            action,
        };
        assert!(matches!(
            app.handle(ev(11, false, 1), false).as_slice(),
            [Intent::System(controls::Job::Volume(1))]
        ));
        assert!(app.handle(ev(11, false, 0), false).is_empty());
        assert!(app.handle(ev(0, false, 1), false).is_empty());
        assert!(app.handle(ev(0, false, 0), false).is_empty());
        assert_eq!(app.view, 0);
        assert!(matches!(
            app.handle(ev(18, true, 2), true).as_slice(),
            [Intent::System(controls::Job::Brightness(-1))]
        ));
        assert!(matches!(
            app.handle(ev(16, false, 1), true).as_slice(),
            [Intent::System(controls::Job::Media(16))]
        ));
        assert!(app.handle(ev(16, false, 0), true).is_empty());
    }

    #[test]
    fn cleanup_requires_two_matching_long_presses() {
        let mut app = App::new(
            json!({"ui_lang":"ko","machines":[{"name":"Local","mole":true},{"name":"Remote","ssh":"test-mac","mole":true}]}),
        );
        app.go(4);
        app.press(1, Duration::ZERO);
        assert_eq!(app.page, 17);
        assert_eq!(app.device_idx, 1);
        for i in 7..=9 {
            assert!(app.press(i, Duration::ZERO).is_empty());
            assert!(app.press(i, LONG).is_empty());
            assert!(matches!(app.press(i,LONG).as_slice(),
                [Intent::Cleanup(m,a)] if m.ssh.as_deref()==Some("test-mac") && *a==machines::Action::ALL[(i-7) as usize]));
        }
        app.press(7, LONG);
        assert!(app.press(8, LONG).is_empty());
        app.dev_armed.as_mut().unwrap().2 = Instant::now() - ARM;
        assert!(app.press(8, LONG).is_empty());
    }
}

#[cfg(test)]
mod hardware_tests {
    use super::*;
    use crate::deck::Renderer;

    #[test]
    #[ignore = "requires an attached D200 and exclusive access to its HID interface"]
    fn attached_d200_accepts_dashboard_pages_and_brightness() {
        let cfg = json!({"ui_lang":"en","device_brightness":80,"market":{"enabled":true}});
        let dev = Device::open(&cfg).unwrap();
        let renderer = Renderer::new().unwrap();
        let mut app = App::new(cfg);
        let quota = json!({
            "claude":{"rate_limits":{"five_hour":{"used_percentage":25},"seven_day":{"used_percentage":30}}},
            "codex":{"primary":{"used_percent":42},"secondary":{"used_percent":15}},
            "agy":{"status":"SUCCESS","command":{"data":{"groups":[{"name":"Default","buckets":[
                {"window":"5h","remaining_fraction":0.7},{"window":"weekly","remaining_fraction":0.8}
            ]}]}}}
        });
        app.data.llms = limits::fixtures(&quota);
        dev.keepalive().unwrap();
        for level in LEVELS {
            dev.brightness(level).unwrap();
            std::thread::sleep(Duration::from_millis(120));
        }
        dev.brightness(LEVELS[app.bright_idx]).unwrap();
        let send = |app: &App| {
            let (tiles, wide) = app.render(util::now(), false);
            dev.send(1, &renderer.bundle(&tiles, &wide).unwrap())
                .unwrap();
        };
        for page in [0, 1, 2, 3, 4, 16, 17] {
            app.page = page;
            send(&app);
        }
        app.page = 6;
        for (view, label) in market::LABELS.into_iter().enumerate() {
            app.view = view;
            app.data.market[view] = market::Snapshot {
                quotes: Some(vec![market::Quote {
                    name: label.to_owned(),
                    change: Some(1.2),
                    price: "70,000".into(),
                    ..Default::default()
                }]),
                indices: vec![
                    market::Index {
                        name: "KOSPI".into(),
                        price: "3,000.00".into(),
                        change: Some(1.2),
                        status: "OPEN".into(),
                    },
                    market::Index {
                        name: "KOSDAQ".into(),
                        price: "1,000.00".into(),
                        change: Some(-0.5),
                        status: "OPEN".into(),
                    },
                ],
                breadth: (100, 70),
            };
            send(&app);
        }
        app.page = 0;
        send(&app);
    }
}
