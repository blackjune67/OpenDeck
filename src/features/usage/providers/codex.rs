//! Codex: 실시간 사용량 API, 실패하면 최근 세션 로그. 기본으로 켜져 있다.

use super::used;
use crate::features::usage::model::{Llm, ProviderId, FIVE, WEEK};
use crate::features::usage::service::{usage_status, UsageProvider};
use crate::util::{iso, now, number, read, text};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};
use walkdir::WalkDir;

/// 덱과 웹이 함께 쓰는 조회 결과의 유효 시간
const CACHE: Duration = Duration::from_secs(25);

pub fn enabled(cfg: &Value) -> bool {
    cfg["codex"]["enabled"] != false
}

pub(in crate::features::usage) fn parse(d: &Value, live: bool) -> Llm {
    let mut m = Llm::new(ProviderId::CODEX, "CODEX", "#10a37f");
    let (data, week, five, reset) = if live {
        (
            &d["rate_limit"],
            "primary_window",
            "secondary_window",
            "reset_at",
        )
    } else {
        (d, "primary", "secondary", "resets_at")
    };
    // Prefer the actual duration. Older snapshots without it use the reference ordering.
    let span = |w: &Value| {
        w["limit_window_seconds"]
            .as_i64()
            .or_else(|| w["window_minutes"].as_i64()?.checked_mul(60))
    };
    let (five, week) = if span(&data[week]) == Some(FIVE) || span(&data[five]) == Some(WEEK) {
        (week, five)
    } else {
        (five, week)
    };
    for (index, (key, duration)) in [(five, FIVE), (week, WEEK)].into_iter().enumerate() {
        let w = &data[key];
        if span(w).is_none_or(|s| s == duration) {
            m.windows[index] = used(w, "used_percent", reset, duration);
        }
    }
    m
}

fn latest(home: &Path) -> Option<(i64, Value)> {
    let cutoff = SystemTime::now() - Duration::from_secs(8 * 86400);
    let mut latest: Option<(DateTime<Utc>, Value)> = None;
    for file in WalkDir::new(home.join(".codex/sessions"))
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|s| s == "jsonl"))
    {
        if !file
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .is_some_and(|t| t >= cutoff)
        {
            continue;
        }
        if let Ok(fp) = std::fs::File::open(file.path()) {
            for line in BufReader::new(fp)
                .lines()
                .map_while(Result::ok)
                .filter(|s| s.contains("\"token_count\""))
            {
                let Ok(d) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let p = &d["payload"];
                let limits = &p["rate_limits"];
                if p["type"] != "token_count"
                    || limits["limit_id"].as_str().is_some_and(|id| id != "codex")
                    || !["primary", "secondary"]
                        .iter()
                        .any(|key| number(&limits[*key]["used_percent"]).is_some())
                {
                    continue;
                }
                if let Some(ts) = iso(&d["timestamp"])
                    .filter(|t| latest.as_ref().is_none_or(|(last, _)| t > last))
                {
                    latest = Some((ts, limits.clone()));
                }
            }
        }
    }
    latest.map(|(at, v)| (at.timestamp(), v))
}

#[derive(Clone)]
pub(in crate::features::usage) struct Sample {
    pub(in crate::features::usage) model: Llm,
    pub(in crate::features::usage) checked: i64,
    pub(in crate::features::usage) live: bool,
}

fn source(home: &Path) -> Sample {
    let d = read(home.join(".codex/auth.json"));
    let tokens = &d["tokens"];
    if let Some(token) = tokens["access_token"].as_str() {
        let result = ureq::get("https://chatgpt.com/backend-api/wham/usage")
            .timeout(Duration::from_secs(8))
            .set("Authorization", &format!("Bearer {token}"))
            .set("ChatGPT-Account-Id", text(&tokens["account_id"]))
            .set("User-Agent", "codex-cli")
            .set("Accept", "application/json")
            .call()
            .ok()
            .and_then(|r| r.into_json::<Value>().ok());
        if let Some(data) = result {
            let model = parse(&data, true);
            if model.binding().is_some() {
                return Sample {
                    model,
                    checked: now(),
                    live: true,
                };
            }
        }
    }
    let (checked, data) = latest(home).unwrap_or_default();
    Sample {
        model: parse(&data, false),
        checked,
        live: false,
    }
}

/// 조회 결과 캐시. 작업 스레드만 잠그며 USB 루프는 잠그지 않는다.
/// 인증 정보와 원본 응답은 담지 않는다.
pub struct Codex {
    cache: Mutex<Option<(Instant, Sample)>>,
    source: fn(&Path) -> Sample,
}

impl Default for Codex {
    fn default() -> Self {
        Self::new(source)
    }
}

impl Codex {
    pub(in crate::features::usage) fn new(source: fn(&Path) -> Sample) -> Self {
        Self {
            cache: Mutex::default(),
            source,
        }
    }

    /// `~/.codex`가 없으면 열이 없다. 조회 중에는 잠금을 쥐어 동시 요청이 한 번의 조회를 함께 쓴다.
    pub(in crate::features::usage) fn sample(&self, home: &Path) -> Option<Sample> {
        if !home.join(".codex").is_dir() {
            return None;
        }
        let mut cache = self.cache.lock().unwrap();
        if cache.as_ref().is_none_or(|(at, _)| at.elapsed() >= CACHE) {
            let sample = (self.source)(home);
            *cache = Some((Instant::now(), sample));
        }
        let mut sample = cache.as_ref()?.1.clone();
        let at = now();
        // 리셋이 지났거나 범위를 벗어난 값, 기간보다 오래된 로그 값은 지운다.
        for window in &mut sample.model.windows {
            if window.reset.is_some_and(|t| t <= at)
                || window.remaining.is_some_and(|n| !(0.0..=1.0).contains(&n))
                || (!sample.live && sample.checked < at - window.span)
            {
                window.remaining = None;
                window.reset = None;
            }
        }
        Some(sample)
    }

    /// `/api/codex` 응답. 사용률(%)로 돌려준다.
    pub fn status(&self, home: &Path) -> Value {
        let Some(sample) = self.sample(home) else {
            return json!({"state":"missing"});
        };
        if sample.model.binding().is_none() {
            return json!({"state": if sample.checked == 0 { "waiting" } else { "stale" }});
        }
        usage_status(
            &sample.model,
            sample.checked,
            if sample.live { "live" } else { "log" },
        )
    }
}

impl UsageProvider for Codex {
    fn id(&self) -> ProviderId {
        ProviderId::CODEX
    }

    fn collect(&self, home: &Path, cfg: &Value) -> Option<Llm> {
        if !enabled(cfg) {
            return None;
        }
        self.sample(home).map(|sample| sample.model)
    }
}
