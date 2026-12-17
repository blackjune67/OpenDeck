//! 페이지 이동, 폴더 경로, 홈 바로 가기, 설정 저장 뒤 위치 복원

use super::{App, Feed, Intent, Page};
use crate::system::controls::{self, Action};
use crate::{dashboard, util};
use serde_json::{json, Value};

/// 홈 화면(0페이지) 바로 가기: (설정 이름, 가는 페이지, 제목, 설명, 색)
pub const HOME_ITEMS: [(&str, Page, &str, &str, &str); 4] = [
    ("summary", Page::Summary, "요약", "서비스 사용량", "#7aa2f7"),
    ("limits", Page::Limits, "한도", "LLM 상세", "#bb9af7"),
    ("machines", Page::Machines, "머신", "CPU·디스크", "#73daca"),
    ("stocks", Page::Stocks, "주식", "히트맵", "#e0af68"),
];
/// 없앤 바로 가기. 저장된 설정에 남아 있으면 웹 저장은 받아 주고, 기기에서는 빈 칸으로 둔다.
pub const RETIRED_HOME_ITEMS: [&str; 1] = ["agents"];
/// 한도는 요약에서 열고, 다른 바로 가기는 원래 위치에 둔다.
pub const HOME_DEFAULT: [&str; 10] = ["summary", "", "", "machines", "", "stocks", "", "", "", ""];

impl App {
    /// 지금 화면이 들어올 때 새로 받아야 하는 데이터
    pub(crate) fn page_feed(&self) -> Option<Feed> {
        match self.nav.page {
            Page::Stocks => Some(Feed::Market(self.nav.view)),
            Page::MachineDetail => Some(Feed::Machines(Some(self.nav.device_idx))),
            Page::Home | Page::Summary | Page::Limits | Page::Machines => None,
        }
    }

    /// 페이지를 연다.
    pub(crate) fn go(&mut self, p: Page) -> Vec<Intent> {
        if self.nav.page != p {
            self.toast = None;
            self.dev_armed = None;
        }
        self.nav.limit_focus = None;
        self.nav.page = p;
        self.page_feed().map(Intent::Refresh).into_iter().collect()
    }

    /// 지금 폴더(또는 홈)의 레이아웃 페이지 목록
    pub(crate) fn layout_pages(&self) -> &Value {
        let mut pages = &controls::profile(&self.cfg)["home_pages"];
        for &(page, slot) in &self.nav.folder_path {
            pages = &pages[page][slot]["pages"];
        }
        pages
    }

    /// 화면 위 열 칸이 기본 할당 대신 폴더나 둘째 홈의 칸을 쓰는지
    pub(crate) fn local_shortcuts(&self) -> bool {
        self.nav.page == Page::Home
            && (!self.nav.folder_path.is_empty() || self.nav.layout_page != 0)
    }

    pub(crate) fn shortcuts(&self) -> [Value; 10] {
        let pages = self.layout_pages();
        let page = if pages.is_array() {
            &pages[self.nav.layout_page]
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

    pub(crate) fn reset_home(&mut self) {
        self.cancel_presses();
        self.nav.folder_path.clear();
        self.nav.layout_page = 0;
        self.go(Page::Home);
    }

    pub(in crate::app) fn navigate(&mut self, action: Action) -> Vec<Intent> {
        match action {
            Action::Next(d) => return self.step_page(d),
            Action::Home => self.reset_home(),
            Action::Up => match self.nav.page {
                Page::Home => {
                    if let Some((page, _)) = self.nav.folder_path.pop() {
                        self.nav.layout_page = page;
                    }
                }
                page => return self.go(page.parent(self.nav.limit_focus.is_some())),
            },
            _ => unreachable!(),
        }
        vec![]
    }

    /// 홈과 폴더의 페이지 이동은 기능 화면 사이의 전환 설정과 무관하다.
    pub(crate) fn paging_enabled(&self) -> bool {
        !self.nav.page.in_feature_cycle() || self.cfg["feature_page_switching"] == true
    }

    // Keep navigation from the launching layout available on feature screens.
    pub(crate) fn feature_navigation(&self, i: u8) -> Option<&str> {
        if self.nav.page == Page::Home || i >= 10 {
            return None;
        }
        if self.nav.folder_path.is_empty()
            && self.nav.layout_page == 0
            && controls::assignment(&self.cfg, &format!("btn:{i}")).is_some()
        {
            return None;
        }
        self.layout_pages()[self.nav.layout_page][i as usize]
            .as_str()
            .filter(|id| matches!(*id, "up" | "home" | "page_prev" | "page_next"))
    }

    // Runtime-only escape for a layout saved with different hardware.
    // Use the same page graph as the editor, including indirect exits.
    pub(crate) fn fallback_home(&self) -> Option<u8> {
        let profile = controls::profile(&self.cfg);
        let display = &profile["assignments"];
        let free = |i: u8| display[format!("btn:{i}")].is_null();
        if self.nav.page == Page::Home && !self.nav.folder_path.is_empty() {
            let pages = util::list(self.layout_pages());
            let shared = dashboard::shared_navigation(profile, self.extra_inputs);
            if dashboard::reachable_exits(pages, &shared).get(self.nav.layout_page) == Some(&false)
            {
                let row = &pages[self.nav.layout_page];
                return (0..10u8)
                    .rev()
                    .find(|&i| row[i as usize] == "")
                    .or_else(|| free(13).then_some(13))
                    .or(Some(9));
            }
        }
        // The stock panel has its own hold-to-go-up gesture. Only an explicit
        // wide-key assignment can take that exit away.
        if self.nav.page == Page::Stocks && self.display_binding(13).is_some() {
            let mut shared = dashboard::shared_navigation(profile, self.extra_inputs);
            if free(11) {
                shared[1] = "";
            }
            let exit = |id: &str| {
                matches!(id, "home" | "up" | "page:0")
                    || (self.paging_enabled() && matches!(id, "page_prev" | "page_next"))
            };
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
                    .find(|&i| free(i) && self.feature_navigation(i).is_none())
                    .or_else(|| free(11).then_some(11));
            }
        }
        None
    }

    pub(in crate::app) fn step_page(&mut self, d: i8) -> Vec<Intent> {
        // 폴더에서 연 기능도 현재 폴더 위치를 유지한 채 기능끼리만 이동한다.
        if self.nav.page.in_feature_cycle() {
            return if self.paging_enabled() {
                self.go(self.nav.page.step(d))
            } else {
                vec![]
            };
        }
        if self.nav.limit_focus.is_some() && d < 0 {
            return self.go(Page::Summary);
        }
        let count = util::list(self.layout_pages()).len();
        if !self.nav.folder_path.is_empty() || (self.nav.page == Page::Home && count > 0) {
            self.go(Page::Home);
            // Like browser back/forward: stop at the first and last page instead of wrapping.
            self.nav.layout_page = (self.nav.layout_page as isize + d as isize)
                .clamp(0, count.saturating_sub(1) as isize)
                as usize;
            return vec![];
        }
        self.go(self.nav.page.step(d))
    }

    /// 설정 저장 뒤 폴더 위치를 새 트리에서 다시 찾는다.
    pub fn reconcile_view(&mut self, previous: &Value) {
        if controls::profile(previous) != controls::profile(&self.cfg) {
            self.cancel_presses();
        }
        if previous["profiles"]["active"] != self.cfg["profiles"]["active"] {
            self.reset_home();
            return;
        }
        let home = &controls::profile(&self.cfg)["home_pages"];
        if !self.nav.folder_path.is_empty() {
            let mut pages = &controls::profile(previous)["home_pages"];
            let mut old = None;
            let mut parent = None;
            for &(p, s) in &self.nav.folder_path {
                parent = old.map(|folder| (folder, p));
                let folder = &pages[p][s];
                old = Some(folder);
                pages = &folder["pages"];
            }
            let old = old.expect("non-empty folder path");
            if let Some(path) = locate_folder(home, old) {
                self.nav.folder_path = path;
            } else if let Some((path, page)) =
                parent.and_then(|(node, p)| locate_folder(home, node).map(|path| (path, p)))
            {
                self.nav.folder_path = path;
                self.nav.layout_page = page;
                self.go(Page::Home);
            } else {
                self.reset_home();
            }
        }
        if self.nav.layout_page >= util::list(self.layout_pages()).len() {
            self.nav.layout_page = 0;
        }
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
