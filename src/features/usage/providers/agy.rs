//! Agy: 기본으로 꺼져 있다. 빈 호스트와 `local`은 이 컴퓨터, 나머지는 SSH로 조회한다.
//! 원격은 수집기 캐시를 먼저 보고, 없으면 CLI로 직접 묻는다.

use crate::features::usage::model::{Limit, Llm, ProviderId};
use crate::features::usage::service::{usage_status, UsageProvider};
use crate::util::{host as on_host, iso, json, list, now, number, run, shell_quote, text};
use serde_json::Value;
use std::{
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};

/// 덱과 웹이 함께 쓰는 조회 결과의 유효 시간
const CACHE: Duration = Duration::from_secs(25);

/// 조회 대상. 켜져 있지 않으면 `None`, 이 컴퓨터면 빈 문자열이다.
pub fn host(cfg: &Value) -> Option<&str> {
    (cfg["agy"]["enabled"] == true).then(|| match text(&cfg["agy"]["host"]).trim() {
        "local" => "",
        target => target,
    })
}

/// 활성 그룹의 기간별 최저 잔여율을 쓴다.
pub(in crate::features::usage) fn parse(data: &Value, login: bool, collector: bool) -> Llm {
    let mut m = Llm::new(ProviderId::AGY, "AGY", "#7aa2f7");
    m.login = login;
    m.collector = collector;
    if data["status"] != "SUCCESS" || !data["error"].is_null() {
        return m;
    }
    for group in list(&data["command"]["data"]["groups"]) {
        if text(&group["name"]).trim().is_empty()
            || group["disabled"] == true
            || group["enabled"] == false
        {
            continue;
        }
        for bucket in list(&group["buckets"]) {
            if bucket["disabled"] == true || bucket["enabled"] == false {
                continue;
            }
            let i = match text(&bucket["window"]) {
                "5h" => 0,
                "weekly" => 1,
                _ => continue,
            };
            let Some(v) = bucket["remaining_fraction"]
                .as_f64()
                .filter(|r| (0.0..=1.0).contains(r))
            else {
                continue;
            };
            let r = &bucket["reset_time"];
            let reset = iso(r).map(|d| d.timestamp());
            if !r.is_null() && reset.is_none() {
                continue;
            }
            let l = &mut m.windows[i];
            if l.remaining.is_none_or(|old| v < old) {
                l.remaining = Some(v);
                l.reset = reset;
            }
        }
    }
    m
}

const DIRECT: &str = r#"
cd "$HOME" || exit 1
export PATH="$PATH:$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin"
command -v agy >/dev/null || exit 127
version=$(agy --version 2>/dev/null) || exit 1
if [[ $version =~ (^|[^0-9.])v?([0-9]+)\.([0-9]+)\.([0-9]+)($|[^a-zA-Z0-9_.-]) ]]; then
  major=${BASH_REMATCH[2]}; minor=${BASH_REMATCH[3]}; patch=${BASH_REMATCH[4]}
  if (( major > 1 || (major == 1 && (minor > 5 || (minor == 5 && patch >= 22))) )); then
    exec agy usage --json </dev/null
  fi
  (( major == 1 && (minor > 1 || (minor == 1 && patch >= 11)) )) || exit 2
else
  exit 1
fi
dir=$(mktemp -d) || exit 1
trap 'rm -f "$dir/out" "$dir/err"; rmdir "$dir"' EXIT
agy -p /usage --output-format json </dev/null >"$dir/out" 2>"$dir/err" &
pid=$!
for ((i=0; i<60; i++)); do
  if grep -qi 'authentication required' "$dir/out" "$dir/err"; then kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; exit 3; fi
  if ! kill -0 "$pid" 2>/dev/null; then wait "$pid" && cat "$dir/out"; exit $?; fi
  sleep 1
done
kill "$pid" 2>/dev/null
wait "$pid" 2>/dev/null
exit 1
"#;

#[derive(Clone)]
pub(in crate::features::usage) struct Sample {
    pub(in crate::features::usage) target: String,
    pub(in crate::features::usage) fetched: Instant,
    pub(in crate::features::usage) model: Llm,
    pub(in crate::features::usage) checked: i64,
    /// 자료가 없을 때의 상태: login, missing, unavailable
    pub(in crate::features::usage) state: &'static str,
}

fn source(target: &str) -> Sample {
    let sample = |payload: &Value, state, checked, collector| Sample {
        target: target.to_owned(),
        fetched: Instant::now(),
        model: parse(payload, state == "login", collector),
        checked,
        state,
    };
    let remote = (!target.is_empty()).then_some(target);
    if remote.is_some() {
        let cached = json(on_host(remote, "cat ~/.cache/agentdeck/agy_usage.json", 20));
        if let (Some(checked), Some(code)) = (number(&cached["checked"]), number(&cached["code"])) {
            if (0.0..=900.).contains(&(now() as f64 - checked)) {
                return sample(
                    if code == 0. {
                        &cached["payload"]
                    } else {
                        &Value::Null
                    },
                    if code == 3. { "login" } else { "unavailable" },
                    checked as i64,
                    true,
                );
            }
        }
    }
    let direct = if remote.is_some() {
        on_host(remote, DIRECT, 90)
    } else {
        run(
            std::process::Command::new("/bin/bash").args(["-c", DIRECT]),
            "",
            15,
        )
    };
    let Ok(result) = direct else {
        return sample(&Value::Null, "unavailable", now(), false);
    };
    let payload = if result.status.success() {
        serde_json::from_slice(&result.stdout).unwrap_or_default()
    } else {
        Value::Null
    };
    let error = String::from_utf8_lossy(&result.stderr).to_ascii_lowercase();
    let state = match result.status.code() {
        Some(127) => "missing",
        Some(3) => "login",
        _ if error.contains("please sign in") || error.contains("authentication required") => {
            "login"
        }
        _ => "unavailable",
    };
    sample(&payload, state, now(), false)
}

/// 조회 결과 캐시. 대상이 바뀌면 다시 조회한다.
pub struct Agy {
    cache: Mutex<Option<Sample>>,
    source: fn(&str) -> Sample,
}

impl Default for Agy {
    fn default() -> Self {
        Self::new(source)
    }
}

impl Agy {
    pub(in crate::features::usage) fn new(source: fn(&str) -> Sample) -> Self {
        Self {
            cache: Mutex::default(),
            source,
        }
    }

    pub(in crate::features::usage) fn sample(&self, target: &str) -> Sample {
        let mut cache = self.cache.lock().unwrap();
        if cache
            .as_ref()
            .is_none_or(|s| s.target != target || s.fetched.elapsed() >= CACHE)
        {
            *cache = Some((self.source)(target));
        }
        let mut sample = cache.as_ref().unwrap().clone();
        // 리셋이 지난 기간만 지운다.
        for window in &mut sample.model.windows {
            if window.reset.is_some_and(|at| at <= now()) {
                *window = Limit {
                    span: window.span,
                    ..Limit::default()
                };
            }
        }
        sample
    }

    /// `/api/agy` 응답
    pub fn status(&self, target: &str) -> Value {
        let sample = self.sample(target);
        if sample.model.binding().is_none() {
            return serde_json::json!({"state":sample.state});
        }
        usage_status(&sample.model, sample.checked, "live")
    }
}

impl UsageProvider for Agy {
    fn id(&self) -> ProviderId {
        ProviderId::AGY
    }

    fn collect(&self, _home: &Path, cfg: &Value) -> Option<Llm> {
        host(cfg).map(|target| self.sample(target).model)
    }

    /// 대상 컴퓨터에서 `agy`를 여는 셸 명령
    fn login_command(&self, cfg: &Value) -> Option<String> {
        let target = host(cfg)?;
        Some(if target.is_empty() {
            r#"PATH="$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH" agy"#.to_owned()
        } else {
            format!(
                r#"ssh -t -- {} 'PATH="$HOME/.local/bin:/opt/homebrew/bin:$PATH" agy'"#,
                shell_quote(target)
            )
        })
    }
}
