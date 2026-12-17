//! 의도 실행, 조회 작업 시작과 중복 방지, 작업 결과 전달

use super::Runtime;
use crate::app::{App, Feed, Followup, Intent, Update};
use crate::features::usage::ProviderId;
use crate::integrations::{agents, machines, market, worktrees};
use crate::system::{apps, controls::LEVELS};
use crate::util;
use anyhow::Result;
use serde_json::json;

impl Runtime {
    /// 배경에서 조회한다. 같은 대상이 진행 중이면 다시 시작하지 않는다.
    pub(crate) fn refresh(&mut self, app: &App, feed: Feed) {
        if matches!(feed, Feed::Market(_)) && app.cfg["market"]["enabled"] != true {
            return;
        }
        if !self.pending.insert(feed) {
            return;
        }
        let cfg = app.cfg.clone();
        let home = self.home.clone();
        let send = self.send.clone();
        let usage = self.dashboard.live.usage.clone();
        let market = if let Feed::Market(view) = feed {
            Some(self.market[view].clone())
        } else {
            None
        };
        std::thread::spawn(move || {
            let value = match feed {
                Feed::Limits => Update::Limits(usage.collect(&home, &cfg)),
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
    pub(super) fn dry(&self, m: machines::Machine, force: bool) {
        let send = self.send.clone();
        let home = self.home.clone();
        std::thread::spawn(move || {
            machines::dry_run(&m, &home, force);
            let _ = send.send(Update::Dry(m.name));
        });
    }
    pub(crate) fn apply(&mut self, app: &mut App, intent: Intent) -> Result<()> {
        let cfg = app.cfg.clone();
        match intent {
            Intent::Refresh(f) => self.refresh(app, f),
            Intent::Brightness(i) => {
                if let Some(deck) = &mut self.deck {
                    deck.output.brightness(LEVELS[i]);
                }
                if app.set_brightness(i) {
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
            Intent::Login(id) => {
                if let Some(cmd) = self.dashboard.live.usage.login_command(id, &cfg) {
                    let cmd = cmd.replace('\\', "\\\\").replace('"', "\\\"");
                    let send = self.send.clone();
                    std::thread::spawn(move || {
                        let ok=util::osa(&format!("tell application \"Terminal\"\nactivate\ndo script \"{cmd}\"\nend tell"));
                        let (title, lines) = login_toast(id, ok);
                        let _ = send.send(Update::Toast(title, lines));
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
    /// 작업 결과를 반영한다. 조회 시작 뒤 설정이 바뀌었으면 결과를 버리고 다시 요청한다.
    pub(super) fn update(&mut self, app: &mut App, result: Update) {
        match result {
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
            Update::Dry(name) => {
                self.dry_running.remove(&name);
                for m in app.data.machines.iter_mut().filter(|m| m.name == name) {
                    m.reload_dry(&self.home);
                }
                return;
            }
            Update::Cleanup(ref m, ..) => {
                self.running_cleanup.remove(&m.name);
            }
            Update::WorktreeAction(_, _, ref result) => {
                let path = result.split_once('\n').map_or(result.as_str(), |(p, _)| p);
                self.running_worktrees.remove(path);
            }
            _ => {}
        }
        for next in app.receive(result) {
            match next {
                Followup::Done(feed) => {
                    self.pending.remove(&feed);
                }
                Followup::Refresh(feed) => self.refresh(app, feed),
                Followup::DryRun(m, force) => {
                    if self.dry_running.insert(m.name.clone()) {
                        self.dry(*m, force);
                    }
                }
            }
        }
    }
}

/// 로그인 터미널을 연 뒤의 알림
pub(super) fn login_toast(id: ProviderId, opened: bool) -> (String, Vec<String>) {
    let lines = if opened {
        vec![
            "터미널에서 로그인".into(),
            format!("끝나면 {} 종료", id.as_str()),
        ]
    } else {
        vec!["터미널을 못 열었어요".into()]
    };
    (id.label(), lines)
}
