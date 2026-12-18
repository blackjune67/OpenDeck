//! 기기가 지금 보여 주는 위치와 그 위치의 버전(`view_id`).
//!
//! 홈 계열은 모두 `Page::Home`이라 폴더 경로와 레이아웃 페이지까지 있어야 실제 위치가 된다.
//! 위치·연결·활성 프로필·표시할 배치가 바뀔 때마다 새 `view_id`를 발급한다. 같은 위치로
//! 돌아와도 이전 응답과 구별된다. 시각이나 시세처럼 프레임마다 바뀌는 내용은 버전을 바꾸지 않는다.

use super::{App, Page};
use crate::system::controls;
use serde_json::{json, Value};

/// 기기가 보여 주는 한 위치
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub profile_id: String,
    pub page: Page,
    /// 루트부터 각 부모의 (레이아웃 페이지, 칸). 홈 루트는 빈 배열이다.
    pub folder_path: Vec<(usize, usize)>,
    pub layout_page: usize,
    pub view_id: String,
}

impl View {
    pub fn to_json(&self) -> Value {
        json!({
            "profile_id": self.profile_id,
            "page": self.page.id(),
            "folder_path": self.folder_path.iter().map(|&(p, s)| json!([p, s])).collect::<Vec<_>>(),
            "layout_page": self.layout_page,
            "view_id": self.view_id,
        })
    }
}

/// `view_id` 발급 상태. 연결이 끊기면 현재 위치가 없다.
#[derive(Default)]
pub(crate) struct Views {
    /// 서버 실행마다 다른 접두어. 재시작 뒤의 응답과 섞이지 않게 한다.
    session: String,
    seq: u64,
    current: Option<View>,
    /// 마지막으로 확인한 설정 버전과 그때 보이던 배치
    cfg_rev: Option<u64>,
    layout: Value,
    stocks: Option<(usize, crate::features::market::Settings)>,
    paging_enabled: bool,
    extra_inputs: bool,
}

impl Views {
    pub(crate) fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Self {
            session: format!("{:x}", (nanos as u64) ^ u64::from(std::process::id())),
            ..Self::default()
        }
    }
}

impl App {
    /// 지금 위치를 확인하고, 바뀌었으면 새 `view_id`를 발급한다. 여러 번 불러도 같다.
    /// `cfg_rev`는 설정이 바뀔 때 커지는 값으로, 바뀐 때만 배치를 비교한다.
    pub fn sync_view(&mut self, connected: bool, cfg_rev: u64) {
        let paging_enabled = self.paging_enabled();
        let views = &mut self.views;
        if !connected {
            views.current = None;
            return;
        }
        let mut layout_changed =
            views.extra_inputs != self.extra_inputs || views.paging_enabled != paging_enabled;
        views.paging_enabled = paging_enabled;
        views.extra_inputs = self.extra_inputs;
        let stock_id = (self.nav.page == Page::Stocks).then_some(self.nav.view);
        if stock_id != views.stocks.as_ref().map(|(v, _)| *v)
            || (stock_id.is_some() && views.cfg_rev != Some(cfg_rev))
        {
            let next = stock_id.map(|id| {
                (
                    id,
                    crate::features::market::Settings::read(&self.cfg["market"]),
                )
            });
            if let (Some((id, settings)), Some((old, previous))) = (&next, &views.stocks) {
                layout_changed |= id != old
                    || settings.changed(previous, *id)
                    || settings.neighbors(*id) != previous.neighbors(*old);
            }
            views.stocks = next;
        }
        if views.cfg_rev != Some(cfg_rev) {
            views.cfg_rev = Some(cfg_rev);
            let layout = shown_layout(&self.cfg);
            if views.layout != layout {
                views.layout = layout;
                layout_changed = true;
            }
        }
        let profile_id = controls::profile(&self.cfg)["id"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let same = views.current.as_ref().is_some_and(|v| {
            v.profile_id == profile_id
                && v.page == self.nav.page
                && v.folder_path == self.nav.folder_path
                && v.layout_page == self.nav.layout_page
        });
        if same && !layout_changed {
            return;
        }
        views.seq += 1;
        views.current = Some(View {
            profile_id,
            page: self.nav.page,
            folder_path: self.nav.folder_path.clone(),
            layout_page: self.nav.layout_page,
            view_id: format!("{}-{}", views.session, views.seq),
        });
    }

    /// 마지막 [`App::sync_view`]가 확인한 위치. 미연결이면 `None`이다.
    pub fn view(&self) -> Option<&View> {
        self.views.current.as_ref()
    }
}

/// 기기 화면에 그려지는 배치: 활성 프로필 전체와 프로필 이전의 홈 배치
fn shown_layout(cfg: &Value) -> Value {
    json!([controls::profile(cfg), cfg["home_layout"]])
}
