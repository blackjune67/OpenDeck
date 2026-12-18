//! Claude Code: status line이 남긴 캐시를 읽는다. 자료가 없어도 열은 유지한다.

use super::used;
use crate::features::usage::model::{Llm, ProviderId, FIVE, WEEK};
use crate::features::usage::service::UsageProvider;
use crate::integrations::claude_statusline;
use crate::util::now;
use serde_json::Value;
use std::path::Path;

pub(in crate::features::usage) fn parse(d: &Value) -> Llm {
    let mut m = Llm::new(ProviderId::CLAUDE, "CLAUDE", "#d97757");
    let rl = &d["rate_limits"];
    m.windows = [
        used(&rl["five_hour"], "used_percentage", "resets_at", FIVE),
        used(&rl["seven_day"], "used_percentage", "resets_at", WEEK),
    ];
    m
}

/// 1시간이 지나거나 기간이 끝난 값은 status line 캐시가 걸러 준다.
pub(in crate::features::usage) fn cached(path: &Path, at: i64) -> Llm {
    parse(&claude_statusline::current(path, at))
}

#[derive(Default)]
pub struct Claude;

impl UsageProvider for Claude {
    fn id(&self) -> ProviderId {
        ProviderId::CLAUDE
    }

    fn collect(&self, home: &Path, _cfg: &Value) -> Option<Llm> {
        Some(cached(&claude_statusline::cache_path(home), now()))
    }
}
