mod agents;
mod controls;
mod dashboard;
mod deck;
mod limits;
mod locale;
mod machines;
mod market;
mod util;
mod worktrees;

use anyhow::{bail, Context, Result};
use controls::{Action, LEVELS};
use deck::{blank, tile, Align, Device, Event, Renderer, Tiles, Wide, DIM};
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
            Self::Limits => &["agy"],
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
    Cleanup(machines::Machine, machines::Action, bool, String),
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
    view: usize,
    device_idx: usize,
    bright_idx: usize,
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
            view: 0,
            device_idx: 0,
            bright_idx: controls::level_index(&cfg),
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
    fn step_page(&mut self, d: i8) -> Vec<Intent> {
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
        if let Some(slot) = controls::decode(e, extra, &self.cfg) {
            let setting = controls::assignment(&self.cfg, &slot.key).map(str::to_owned);
            if let Some(a) = setting {
                self.pressed.remove(&e.index);
                if !slot.down {
                    return vec![];
                }
                return match controls::action(&a, slot.rotation) {
                    Some(Action::System(job)) => vec![Intent::System(job)],
                    Some(Action::Deck(d)) => vec![Intent::Brightness(
                        (self.bright_idx as i32 + d).clamp(0, 3) as usize,
                    )],
                    Some(Action::Page(p)) => self.go(p),
                    Some(Action::Next(d)) => self.step_page(d),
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
                self.go(0);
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
                let p = home_layout(&self.cfg)[i as usize].map_or(255, |k| HOME_ITEMS[k].1);
                self.go(p)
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
        controls::overlays(&mut tiles, &self.cfg);
        locale::render(&mut tiles, &mut wide, self.en);
        (tiles, wide)
    }

    fn render_page(&self, now: i64, blink: bool) -> (Tiles, Wide) {
        let acked = self.acked();
        let (mut tiles, mut wide) = match self.page {
            0 => {
                let mut p = blank();
                for (i, item) in home_layout(&self.cfg).iter().enumerate() {
                    if let Some(&(_, _, name, sub, color)) = item.map(|k| &HOME_ITEMS[k]) {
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
                let header = format!("{page}/{total} 페이지");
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
    deck: Option<Device>,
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
        let market = if let Feed::Market(view) = feed {
            Some(self.market[view].clone())
        } else {
            None
        };
        std::thread::spawn(move || {
            let value = match feed {
                Feed::Limits => Update::Limits(limits::collect(&home, &cfg)),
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
        apply_config(app, previous, self.deck.as_ref())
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
                if let Some(deck) = &self.deck {
                    deck.brightness(LEVELS[i])?;
                }
                app.bright_idx = i;
                if app.cfg["device_brightness"] != LEVELS[i] {
                    app.cfg["device_brightness"] = json!(LEVELS[i]);
                    if let Err(err) = self.dashboard.save(&app.cfg) {
                        eprintln!("warning: could not save brightness: {err:#}");
                    }
                }
            }
            Intent::System(j) => self.system.send(j),
            Intent::Profile(id) => {
                if app.cfg["profiles"]["active"] != id {
                    let mut cfg = app.cfg.clone();
                    cfg["profiles"]["active"] = json!(id);
                    match self.dashboard.save(&cfg) {
                        Ok(()) => app.cfg = cfg,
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
                    let _ = send.send(Update::Cleanup(m, action, ok, message));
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
                    self.dry(m, true);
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

fn apply_config(app: &mut App, previous: &Value, deck: Option<&Device>) -> Result<()> {
    if previous["ui_lang"] != app.cfg["ui_lang"] {
        app.en = locale::english(&app.cfg);
    }
    let brightness = controls::level_index(&app.cfg);
    if brightness != app.bright_idx {
        app.bright_idx = brightness;
        if let Some(deck) = deck {
            deck.brightness(LEVELS[brightness])?;
        }
    }
    if app.cfg["machines"] != previous["machines"] {
        app.data.machines = machines::configured(&app.cfg);
        app.device_idx = 0;
        app.dev_armed = None;
    }
    Ok(())
}

fn connect(cfg: &Value, brightness: usize) -> Result<(Device, Renderer, String)> {
    let deck = Device::open(cfg)?;
    let renderer = Renderer::new()?;
    let product = deck
        .0
        .get_product_string()
        .ok()
        .flatten()
        .unwrap_or_default();
    deck.brightness(LEVELS[brightness])?;
    deck.keepalive()?;
    Ok((deck, renderer, product))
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
pub const HOME_DEFAULT: [&str; 10] = ["summary", "limits", "agents", "machines", "", "stocks", "", "", "", ""];

/// config 의 home_layout(키 0~9 에 놓을 바로 가기 이름, "" = 빈 칸)을 읽는다.
/// 목록이 아니면 기본 배치, 모르는 이름은 빈 칸, 모자라면 빈 칸으로 채운다.
fn home_layout(cfg: &Value) -> [Option<usize>; 10] {
    let find = |name: &str| HOME_ITEMS.iter().position(|it| it.0 == name);
    let mut out = [None; 10];
    match cfg.get("home_layout").and_then(Value::as_array) {
        Some(list) => {
            for (slot, v) in out.iter_mut().zip(list) {
                *slot = v.as_str().and_then(find);
            }
        }
        None => {
            for (slot, name) in out.iter_mut().zip(HOME_DEFAULT) {
                *slot = find(name);
            }
        }
    }
    out
}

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
    let mut renderer = None;
    let mut product = String::new();
    let mut retry = Instant::now();
    let mut last_connection_error = None;
    let mut refresh = Instant::now();
    let mut worktree = Instant::now();
    let mut studio = Instant::now();
    let mut machines = Instant::now();
    let mut keepalive = Instant::now();
    let mut watch_config = Instant::now();
    let mut last_tick = -1;
    let mut last_min = -1;
    let mut dirty = true;
    let mut last_screen = None;
    // 빠르게 화면을 연달아 보냈으면 잠시 뒤 마지막 화면을 한 번 더 보낸다 (기기가 빠뜨린 칸 복구)
    let mut last_send: Option<Instant> = None;
    let mut repair_at: Option<Instant> = None;
    let start = Instant::now();

    loop {
        if rt.deck.is_none() && Instant::now() >= retry {
            retry = Instant::now() + Duration::from_secs(2);
            match connect(&app.cfg, app.bright_idx) {
                Ok((deck, draw, name)) => {
                    rt.deck = Some(deck);
                    renderer = Some(draw);
                    product = name;
                    last_connection_error = None;
                    keepalive = Instant::now();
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

        // 쌓인 웹 요청을 한 바퀴에 모두 처리한다. 한 바퀴에 하나씩이면 기기 읽기(40ms)와
        // 화면 그리기 사이에 요청이 밀려 브라우저가 503 을 받는다 (아이콘 14장 + 설정 + 덱 정보).
        let mut requests_now = Vec::new();
        if rt.deck.is_none() {
            match incoming.recv_timeout(Duration::from_millis(40)) {
                Ok(request) => requests_now.push(request),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(40)),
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
                dirty |= previous != app.cfg;
                if bump {
                    device_error = rt.reload_config(&mut app, &previous).err().or(device_error);
                }
                rt.dashboard.publish(&app, &product, rt.deck.is_some());
                if bump {
                    rt.dashboard.live.bump();
                }
            }
        }
        if device_error.is_none() {
            if let Some(deck) = &rt.deck {
                match deck.events() {
                    Ok(events) => {
                        for e in events {
                            if device_error.is_some() {
                                break;
                            }
                            let extra = controls::model(&product, &app.cfg);
                            if (e.encoder || e.index >= 14)
                                && (app.cfg["debug_input"] == true || app.cfg["log_level"] == "DEBUG")
                            {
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
                            dirty |= e.action == 0 || e.action == 1;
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
            if keepalive.elapsed() >= Duration::from_secs(5) {
                device_error = rt.deck.as_ref().unwrap().keepalive().err();
                keepalive = Instant::now();
            }
            let now = util::now();
            let tick = (start.elapsed().as_millis() / 650) as i64;
            let counts = agents::totals(&app.data.groups, &app.acked());
            dirty |= (tick != last_tick && matches!(app.page, 1 | 3) && counts[0] + counts[1] > 0)
                || now / 60 != last_min;
            if app
                .toast
                .as_ref()
                .is_some_and(|(_, _, t)| *t <= Instant::now())
            {
                app.toast = None;
                dirty = true;
            }
            let mut repairing = false;
            if repair_at.is_some_and(|t| Instant::now() >= t) {
                repair_at = None;
                last_screen = None;
                dirty = true;
                repairing = true;
            }
            if dirty && device_error.is_none() {
                let (mut original, mut original_wide) = app.render_page(now, tick % 2 != 0);
                let (mut sent, mut wide) = (original.clone(), original_wide.clone());
                controls::overlays(&mut sent, &app.cfg);
                locale::render(&mut sent, &mut wide, app.en);
                locale::render(&mut original, &mut original_wide, app.en);
                let screen = (app.page, app.en, original, sent, wide);
                if last_screen.as_ref() != Some(&screen) {
                    let icons = renderer.as_ref().unwrap().icons(&screen.3, &screen.4)?;
                    let bundle = deck::bundle_icons(&icons)?;
                    let write_start = Instant::now();
                    let sent_result = rt.deck.as_ref().unwrap().send(1, &bundle);
                    if app.cfg["debug_input"] == true || app.cfg["log_level"] == "DEBUG" {
                        eprintln!(
                            "screen t={}ms page={} keys={} bytes={} write={}ms repair={} ok={}",
                            start.elapsed().as_millis(),
                            screen.0,
                            icons.len(),
                            bundle.len(),
                            write_start.elapsed().as_millis(),
                            repairing,
                            sent_result.is_ok()
                        );
                    }
                    match sent_result
                    {
                        Ok(()) => {
                            rt.dashboard
                                .screen
                                .publish(screen.0, screen.1, &screen.2, icons);
                            last_screen = Some(screen);
                            let sent_at = Instant::now();
                            if last_send.is_some_and(|t| sent_at.duration_since(t) < Duration::from_millis(500)) {
                                repair_at = Some(sent_at + Duration::from_millis(700));
                            }
                            last_send = Some(sent_at);
                        }
                        Err(err) => device_error = Some(err),
                    }
                }
                dirty = false;
                last_tick = tick;
                last_min = now / 60;
            }
        }
        if let Some(err) = device_error {
            eprintln!("warning: deck disconnected: {err:#}");
            rt.deck = None;
            renderer = None;
            app.pressed.clear();
            last_screen = None;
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
                .unwrap_or_else(|| limits::collect(home, &app.cfg));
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
    let mut args = args.iter();
    let mut config = PathBuf::from("config.json");
    let mut page = None;
    let mut view = None;
    let mut fixture = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") => {
                println!(
                    "agentdeck [--config PATH] [--snapshot PAGE [--view VIEW] [--fixture PATH]]"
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
