//! 배경 작업 결과. 상태에 바로 반영하는 부분과 런타임이 이어서 실행할 부분을 나눈다.

use super::{App, Feed};
use crate::features::market;
use crate::features::usage;
use crate::integrations::machines;
use serde_json::Value;

/// 배경 작업이 보낸 결과
pub enum Update {
    /// 조회 결과와 조회 시작 시점의 설정
    Collected(Feed, Value, Box<Update>),
    Limits(Vec<usage::Llm>, i64),
    Machines(Option<usize>, Vec<machines::Machine>),
    Market(usize, market::Snapshot),
    Toast(String, Vec<String>),
    Cleanup(Box<machines::Machine>, machines::Action, bool, String),
    Dry(String),
}

/// 상태 반영 뒤 런타임이 이어서 할 일
pub enum Followup {
    /// 조회가 끝나 다시 요청할 수 있다.
    Done(Feed),
    Refresh(Feed),
    /// 정리 미리보기. `true`면 주기와 상관없이 다시 계산한다.
    DryRun(Box<machines::Machine>, bool),
}

impl App {
    /// 조회·작업 결과를 상태에 반영한다. `Collected`와 `Dry`는 런타임이 직접 처리한다.
    pub fn receive(&mut self, update: Update) -> Vec<Followup> {
        match update {
            Update::Collected(..) | Update::Dry(_) => vec![],
            Update::Limits(m, collected_at) => {
                self.data.usage_updated_at = Some(collected_at);
                self.data.llms = m;
                vec![Followup::Done(Feed::Limits)]
            }
            Update::Machines(detail, mut m) => {
                // A list refresh may finish after a detail refresh. Keep the selected host's trash data.
                for (i, current) in m.iter_mut().enumerate() {
                    if detail != Some(i) {
                        if let Some(old) = self.data.machines.get(i) {
                            current.keep_detail(old);
                        }
                    }
                }
                self.data.machines = m;
                let mut next: Vec<_> = self
                    .data
                    .machines
                    .iter()
                    .filter(|m| m.mole && m.dry_due())
                    .map(|m| Followup::DryRun(Box::new(m.clone()), false))
                    .collect();
                next.push(Followup::Done(Feed::Machines(detail)));
                next
            }
            Update::Market(v, s) => {
                self.data.market[v] = s;
                vec![Followup::Done(Feed::Market(v))]
            }
            Update::Toast(title, lines) => {
                self.message(title, lines, 8);
                vec![]
            }
            Update::Cleanup(m, action, ok, message) => {
                self.message(
                    if ok { "완료" } else { "실패" },
                    vec![m.name.clone(), message],
                    15,
                );
                let mut next = vec![];
                if action != machines::Action::Trash {
                    next.push(Followup::DryRun(m, true));
                }
                let detail = match self.page_feed() {
                    Some(Feed::Machines(i)) => i,
                    _ => None,
                };
                next.push(Followup::Refresh(Feed::Machines(detail)));
                next
            }
        }
    }
}
