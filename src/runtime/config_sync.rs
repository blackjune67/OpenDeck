//! 설정 파일 변경 감지와 웹 저장 결과 반영

use super::{Connection, Runtime};
use crate::app::{App, Feed, Intent};
use crate::dashboard::{ApiRequest, Reply};
use anyhow::Result;
use serde_json::Value;
use std::sync::mpsc::Sender;

/// 응답을 기다리는 웹 요청
pub(super) type Request = (ApiRequest, Sender<Reply>);

/// 한 번의 설정 동기화 결과
#[derive(Default)]
pub(super) struct Synced {
    /// 상태 게시 뒤에 보낼 응답
    pub(super) replies: Vec<(Sender<Reply>, Reply)>,
    pub(super) device_error: Option<anyhow::Error>,
    /// 화면을 다시 그려야 하는지
    pub(super) dirty: bool,
}

impl Runtime {
    /// 바깥에서 바뀐 설정 파일을 먼저 반영하고, 웹 요청을 차례로 처리한다.
    /// `previous`를 요청마다 앞으로 옮겨 같은 변경을 두 번 반영하지 않는다.
    pub(super) fn sync_config(
        &mut self,
        app: &mut App,
        product: &str,
        requests: Vec<Request>,
    ) -> Synced {
        let mut synced = Synced::default();
        let mut previous = app.cfg.clone();
        if self.dashboard.refresh(&mut app.cfg) {
            synced.device_error = self.reload_config(app, &previous).err();
            self.dashboard.publish(app, product, self.deck.is_some());
            self.dashboard.live.bump();
            previous = app.cfg.clone();
            synced.dirty = true;
        }
        for (request, sender) in requests {
            let (result, bump) = self
                .dashboard
                .api(request, app, product, self.deck.is_some());
            synced.replies.push((sender, result));
            let changed = previous != app.cfg;
            synced.dirty |= changed;
            if bump {
                synced.device_error = self
                    .reload_config(app, &previous)
                    .err()
                    .or(synced.device_error);
            }
            self.dashboard.publish(app, product, self.deck.is_some());
            if bump {
                self.dashboard.live.bump();
            }
            if changed {
                previous = app.cfg.clone();
            }
        }
        synced
    }

    /// 증시 캐시를 비우고, 설정이 바뀐 조회만 다시 요청한 뒤 앱 상태를 맞춘다.
    pub(super) fn reload_config(&mut self, app: &mut App, previous: &Value) -> Result<()> {
        if Feed::Market(0).config_changed(previous, &app.cfg) {
            self.market = Default::default();
            app.data.market = Default::default();
        }
        if self.deck.is_some() {
            for intent in app.refreshes() {
                if let Intent::Refresh(feed) = intent {
                    if feed.config_changed(previous, &app.cfg) {
                        self.refresh(app, feed);
                    }
                }
            }
        }
        apply_config(app, previous, self.deck.as_mut())
    }
}

fn apply_config(app: &mut App, previous: &Value, deck: Option<&mut Connection>) -> Result<()> {
    if let Some(level) = app.apply_config(previous) {
        if let Some(deck) = deck {
            deck.output.brightness(level);
        }
    }
    Ok(())
}
