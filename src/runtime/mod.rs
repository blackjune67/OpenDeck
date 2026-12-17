//! 실행 환경: 설정 동기화, 작업 실행과 결과 전달, 채널, 타이머, 하드웨어 연결을 조율한다.

mod config_sync;
mod connection;
mod event_loop;
mod executor;
mod scheduler;

#[cfg(test)]
mod tests;

#[cfg(test)]
pub use connection::connect;
pub use connection::Connection;
pub use event_loop::run;

use crate::app::{Feed, Update};
use crate::dashboard;
use crate::integrations::market;
use crate::system::controls;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
};

pub struct Runtime {
    home: PathBuf,
    dashboard: dashboard::Dashboard,
    deck: Option<Connection>,
    system: controls::System,
    send: Sender<Update>,
    recv: Receiver<Update>,
    /// 진행 중인 조회
    pending: HashSet<Feed>,
    market: [Arc<Mutex<market::Market>>; 6],
    /// 진행 중인 정리·워크트리 작업과 정리 미리보기. 같은 대상은 한 번만 돈다.
    running_cleanup: HashSet<String>,
    running_worktrees: HashSet<String>,
    dry_running: HashSet<String>,
}

impl Runtime {
    fn new(home: PathBuf, dashboard: dashboard::Dashboard) -> Self {
        let (send, recv) = channel();
        Self {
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
            dry_running: HashSet::new(),
        }
    }
}
