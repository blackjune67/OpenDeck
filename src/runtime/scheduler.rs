//! 갱신 일정. 바깥에서 받은 단조 시각과 현재 화면만으로 할 일을 정하고, 실행은 하지 않는다.

use crate::app::{Feed, Page};
use std::time::{Duration, Instant};

/// 웹 요청이 없을 때 설정 파일을 확인하는 간격
pub(super) const CONFIG_POLL: Duration = Duration::from_millis(400);
/// 사용량·머신·증시 주기 갱신
pub(super) const REFRESH: Duration = Duration::from_secs(30);
/// 작업 현황
pub(super) const AGENTS: Duration = Duration::from_secs(5);
/// 머신 화면 밖에서의 머신 목록
pub(super) const MACHINES_IDLE: Duration = Duration::from_secs(60);
pub(super) const WORKTREES: Duration = Duration::from_secs(60);
/// 작업 현황의 깜박임 한 박자
pub(super) const BLINK: Duration = Duration::from_millis(650);

pub(super) struct Schedule {
    config: Instant,
    refresh: Instant,
    agents: Instant,
    machines: Instant,
    worktrees: Instant,
}

impl Schedule {
    /// 모든 주기가 `start`부터 센다. 첫 주기 갱신은 한 주기 뒤다.
    pub(super) fn new(start: Instant) -> Self {
        Self {
            config: start,
            refresh: start,
            agents: start,
            machines: start,
            worktrees: start,
        }
    }

    /// 웹 요청이 왔거나 확인 간격이 지났으면 설정을 확인한다.
    pub(super) fn config_due(&mut self, now: Instant, requests: bool) -> bool {
        if requests || now.duration_since(self.config) >= CONFIG_POLL {
            self.config = now;
            return true;
        }
        false
    }

    /// 기기가 연결돼 있을 때 지금 갱신할 조회. `manual`은 현재 화면의 수동 새로고침 대상이다.
    /// 주기 갱신은 작업 현황과 워크트리를 각자의 주기로 따로 돌리고,
    /// 머신 목록은 머신 화면이 아니면 60초마다만 갱신한다.
    pub(super) fn due(&mut self, now: Instant, page: Page, manual: &[Feed]) -> Vec<Feed> {
        let mut feeds = Vec::new();
        if now.duration_since(self.refresh) >= REFRESH {
            self.refresh = now;
            for &feed in manual {
                match feed {
                    Feed::Worktrees | Feed::Agents => {}
                    Feed::Machines(_)
                        if !matches!(page, Page::Machines | Page::MachineDetail)
                            && now.duration_since(self.machines) < MACHINES_IDLE => {}
                    Feed::Machines(_) => {
                        self.machines = now;
                        feeds.push(feed);
                    }
                    _ => feeds.push(feed),
                }
            }
        }
        if now.duration_since(self.agents) >= AGENTS {
            self.agents = now;
            feeds.push(Feed::Agents);
        }
        if now.duration_since(self.worktrees) >= WORKTREES {
            self.worktrees = now;
            feeds.push(Feed::Worktrees);
        }
        feeds
    }
}

/// 마지막으로 그린 박자와 분
pub(super) struct Redraw {
    tick: i64,
    minute: i64,
}

impl Redraw {
    pub(super) fn new() -> Self {
        Self {
            tick: -1,
            minute: -1,
        }
    }

    /// 프로그램 시작부터의 경과 시간을 깜박임 박자로 바꾼다.
    pub(super) fn tick(elapsed: Duration) -> i64 {
        (elapsed.as_millis() / BLINK.as_millis()) as i64
    }

    /// 입력이나 결과가 없어도 다시 그릴 때: 깜박이는 작업 현황의 새 박자,
    /// 홈 앱 칸의 다섯 박자마다 재확인, 분 전환
    pub(super) fn due(
        &self,
        tick: i64,
        minute: i64,
        blinking: bool,
        apps_visible: impl FnOnce() -> bool,
    ) -> bool {
        (blinking && tick != self.tick)
            || (tick / 5 != self.tick / 5 && apps_visible())
            || minute != self.minute
    }

    pub(super) fn drawn(&mut self, tick: i64, minute: i64) {
        self.tick = tick;
        self.minute = minute;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manual(page: Page) -> Vec<Feed> {
        let mut feeds = vec![Feed::Limits, Feed::Agents, Feed::Machines(None)];
        if page == Page::Stocks {
            feeds.push(Feed::Market(0));
        }
        if page == Page::Agents {
            feeds.push(Feed::Worktrees);
        }
        feeds
    }

    #[test]
    fn periodic_refresh_fires_on_the_boundary_and_once_per_instant() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut s = Schedule::new(start);
        assert!(s
            .due(at(4_999), Page::Summary, &manual(Page::Summary))
            .is_empty());
        assert_eq!(
            s.due(at(5_000), Page::Summary, &manual(Page::Summary)),
            [Feed::Agents]
        );
        assert!(
            s.due(at(5_000), Page::Summary, &manual(Page::Summary))
                .is_empty(),
            "same instant"
        );
        assert_eq!(
            s.due(at(29_999), Page::Summary, &manual(Page::Summary)),
            [Feed::Agents]
        );
        // 머신 화면 밖이면 머신 목록은 60초가 지나야 한다.
        assert_eq!(
            s.due(at(30_000), Page::Summary, &manual(Page::Summary)),
            [Feed::Limits]
        );
        assert!(s
            .due(at(30_000), Page::Summary, &manual(Page::Summary))
            .is_empty());
        assert_eq!(
            s.due(at(60_000), Page::Stocks, &manual(Page::Stocks)),
            [
                Feed::Limits,
                Feed::Machines(None),
                Feed::Market(0),
                Feed::Agents,
                Feed::Worktrees
            ]
        );
        // 작업 현황과 워크트리는 30초 주기에 끼지 않는다.
        assert_eq!(
            s.due(at(90_000), Page::Agents, &manual(Page::Agents)),
            [Feed::Limits, Feed::Agents]
        );
    }

    #[test]
    fn machine_pages_refresh_machines_every_thirty_seconds() {
        let start = Instant::now();
        let mut s = Schedule::new(start);
        for (secs, page) in [(30, Page::Machines), (60, Page::MachineDetail)] {
            let feeds = s.due(start + Duration::from_secs(secs), page, &manual(page));
            assert!(
                feeds.contains(&Feed::Machines(None)),
                "{secs}s page {page:?}"
            );
        }
        // 기기가 없는 동안 호출하지 않으면 다음 호출에서 한 번만 따라잡는다.
        let feeds = s.due(
            start + Duration::from_secs(600),
            Page::Summary,
            &manual(Page::Summary),
        );
        assert_eq!(
            feeds,
            [
                Feed::Limits,
                Feed::Machines(None),
                Feed::Agents,
                Feed::Worktrees
            ]
        );
    }

    #[test]
    fn config_is_checked_on_requests_or_every_400ms() {
        let start = Instant::now();
        let mut s = Schedule::new(start);
        assert!(!s.config_due(start + Duration::from_millis(399), false));
        assert!(s.config_due(start + Duration::from_millis(100), true));
        assert!(!s.config_due(start + Duration::from_millis(499), false));
        assert!(s.config_due(start + Duration::from_millis(500), false));
        assert!(!s.config_due(start + Duration::from_millis(500), false));
    }

    #[test]
    fn redraw_follows_blink_app_recheck_and_minute() {
        assert_eq!(Redraw::tick(Duration::from_millis(649)), 0);
        assert_eq!(Redraw::tick(Duration::from_millis(650)), 1);
        let mut r = Redraw::new();
        assert!(r.due(0, 0, false, || false), "first frame");
        r.drawn(0, 0);
        assert!(!r.due(1, 0, false, || false));
        assert!(r.due(1, 0, true, || false));
        assert!(!r.due(4, 0, false, || true));
        assert!(r.due(5, 0, false, || true));
        assert!(!r.due(5, 0, false, || false));
        assert!(r.due(1, 1, false, || unreachable!()));
    }
}
