//! Usage limit collection for connected AI services.

use crate::{
    deck::{blank, tile, Tile, Tiles, BG, DIM, GREEN, RED, YELLOW},
    util::*,
};
use chrono::{DateTime, Local, Utc};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};
use walkdir::WalkDir;

const FIVE: i64 = 18000;
const WEEK: i64 = 604800;

#[derive(Clone, Copy, Debug, Default)]
struct Limit {
    remaining: Option<f64>,
    reset: Option<i64>,
    span: i64,
}
#[derive(Clone, Debug)]
pub struct Llm {
    name: &'static str,
    color: &'static str,
    windows: [Limit; 2],
    pub login: bool,
    pub collector: bool,
}
impl Llm {
    fn new(name: &'static str, color: &'static str) -> Self {
        Self {
            name,
            color,
            windows: [
                Limit {
                    span: FIVE,
                    ..Limit::default()
                },
                Limit {
                    span: WEEK,
                    ..Limit::default()
                },
            ],
            login: false,
            collector: false,
        }
    }
    fn binding(&self) -> Option<Limit> {
        self.windows
            .into_iter()
            .filter(|l| l.remaining.is_some())
            .min_by(|a, b| a.remaining.unwrap().total_cmp(&b.remaining.unwrap()))
    }
}
fn iso(v: &Value) -> Option<DateTime<Utc>> {
    let s = v.as_str()?;
    DateTime::parse_from_rfc3339(s)
        .or_else(|_| DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f%:z"))
        .ok()
        .map(|d| d.to_utc())
}
pub(crate) fn timestamp(v: &Value) -> Option<i64> {
    v.as_f64()
        .map(|x| x as i64)
        .or_else(|| iso(v).map(|x| x.timestamp()))
}
fn used(d: &Value, percent: &str, reset: &str, span: i64) -> Limit {
    Limit {
        remaining: number(&d[percent]).map(|v| 1. - v / 100.),
        reset: timestamp(&d[reset]),
        span,
    }
}
fn claude(d: &Value) -> Llm {
    let mut m = Llm::new("CLAUDE", "#d97757");
    let rl = &d["rate_limits"];
    m.windows = [
        used(&rl["five_hour"], "used_percentage", "resets_at", FIVE),
        used(&rl["seven_day"], "used_percentage", "resets_at", WEEK),
    ];
    m
}
fn codex(d: &Value, live: bool) -> Llm {
    let mut m = Llm::new("CODEX", "#10a37f");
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
fn latest_codex(home: &Path) -> Option<(i64, Value)> {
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
struct CodexSample {
    model: Llm,
    checked: i64,
    live: bool,
}

fn codex_source(home: &Path) -> CodexSample {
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
            let model = codex(&data, true);
            if model.binding().is_some() {
                return CodexSample {
                    model,
                    checked: now(),
                    live: true,
                };
            }
        }
    }
    let (checked, data) = latest_codex(home).unwrap_or_default();
    CodexSample {
        model: codex(&data, false),
        checked,
        live: false,
    }
}

pub fn codex_enabled(cfg: &Value) -> bool {
    cfg["codex"]["enabled"] != false
}

// The deck and the integration card share a single lookup. Only worker threads
// take this lock, never the USB loop. Keep credentials and raw responses out of it.
#[derive(Default)]
pub struct CodexUsage(Mutex<Option<(Instant, CodexSample)>>);

impl CodexUsage {
    fn sample(&self, home: &Path) -> Option<CodexSample> {
        if !home.join(".codex").is_dir() {
            return None;
        }
        let mut cache = self.0.lock().unwrap();
        if cache
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() >= Duration::from_secs(25))
        {
            let sample = codex_source(home);
            *cache = Some((Instant::now(), sample));
        }
        let mut sample = cache.as_ref()?.1.clone();
        let at = now();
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

    pub fn status(&self, home: &Path) -> Value {
        let Some(sample) = self.sample(home) else {
            return json!({"state":"missing"});
        };
        if sample.model.binding().is_none() {
            return json!({"state": if sample.checked == 0 { "waiting" } else { "stale" }});
        }
        let [five, week] = sample.model.windows;
        let used_percent = |window: Limit| window.remaining.map(|r| 100.0 - r * 100.0);
        json!({
            "state": if sample.live { "live" } else { "log" },
            "checked": sample.checked,
            "five": used_percent(five),
            "week": used_percent(week),
        })
    }
}
fn agy(data: &Value, login: bool, collector: bool) -> Llm {
    let mut m = Llm::new("AGY", "#7aa2f7");
    m.login = login;
    m.collector = collector;
    if data["status"] != "SUCCESS" || data.get("error").is_some() {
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
const AGY_DIRECT: &str = r#"
version=$(agy --version 2>/dev/null) || exit 1
if [[ $version =~ (^|[^0-9.])v?([0-9]+)\.([0-9]+)\.([0-9]+)($|[^a-zA-Z0-9_.-]) ]]; then
  major=${BASH_REMATCH[2]}; minor=${BASH_REMATCH[3]}; patch=${BASH_REMATCH[4]}
  (( major > 1 || (major == 1 && (minor > 1 || (minor == 1 && patch >= 11))) )) || exit 1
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
pub fn agy_host(cfg: &Value) -> Option<&str> {
    (cfg["agy"]["enabled"] == true)
        .then(|| text(&cfg["agy"]["host"]))
        .filter(|h| !h.is_empty())
}
fn agy_source(target: &str) -> Llm {
    let cached = json(host(
        Some(target),
        "cat ~/.cache/agentdeck/agy_usage.json",
        20,
    ));
    if let (Some(checked), Some(code)) = (number(&cached["checked"]), number(&cached["code"])) {
        if (0.0..=900.).contains(&(now() as f64 - checked)) {
            return agy(
                if code == 0. {
                    &cached["payload"]
                } else {
                    &Value::Null
                },
                code == 3.,
                true,
            );
        }
    }
    let result = host(Some(target), AGY_DIRECT, 90).ok();
    let login = result.as_ref().is_some_and(|o| o.status.code() == Some(3));
    let payload = result
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or_default();
    agy(&payload, login, false)
}
fn cached_claude(path: &Path, at: i64) -> Llm {
    claude(&crate::claude_statusline::current(path, at))
}

pub fn collect(home: &Path, cfg: &Value, usage: &CodexUsage) -> Vec<Llm> {
    std::thread::scope(|s| {
        let codex = codex_enabled(cfg).then(|| s.spawn(|| usage.sample(home)));
        let agy = agy_host(cfg).map(|h| s.spawn(move || agy_source(h)));
        let mut out = vec![cached_claude(
            &crate::claude_statusline::cache_path(home),
            now(),
        )];
        if let Some(sample) = codex.and_then(|task| task.join().unwrap()) {
            out.push(sample.model);
        }
        if let Some(task) = agy {
            out.push(task.join().unwrap());
        }
        out
    })
}
pub fn fixtures(data: &Value) -> Vec<Llm> {
    let mut m = vec![claude(&data["claude"])];
    if let Some(d) = data.get("codex") {
        m.push(codex(d, d.get("rate_limit").is_some()));
    }
    if let Some(d) = data.get("agy") {
        m.push(agy(d, false, false));
    }
    m
}
fn until(reset: Option<i64>, now: i64) -> String {
    let Some(sec) = reset.map(|t| t - now) else {
        return "-".into();
    };
    if sec <= 0 {
        "리셋됨".into()
    } else if sec >= 86400 {
        format!("{}d{}h", sec / 86400, sec % 86400 / 3600)
    } else if sec >= 3600 {
        format!("{}h{:02}m", sec / 3600, sec % 3600 / 60)
    } else {
        format!("{}m", sec / 60)
    }
}
fn percent(r: Option<f64>) -> String {
    r.map(|r| format!("{:.0}%", r * 100.))
        .unwrap_or_else(|| "-".into())
}
fn limit_color(r: Option<f64>) -> &'static str {
    match r {
        None => DIM,
        Some(r) if r > 0.4 => GREEN,
        Some(r) if r > 0.15 => YELLOW,
        _ => RED,
    }
}
fn pace(l: Limit, now: i64) -> Option<f64> {
    Some((1. - l.remaining? - (1. - (l.reset? - now) as f64 / l.span as f64).clamp(0., 1.)) * 100.)
}
#[derive(Clone, Copy)]
enum Forecast {
    Fast(f64),
    Waste(f64),
}
impl Forecast {
    fn color(self) -> &'static str {
        match self {
            Self::Fast(_) => RED,
            Self::Waste(_) => YELLOW,
        }
    }
    fn message(self) -> String {
        match self {
            Self::Fast(h) if h < 48. => format!("{}시간 뒤 바닥", h.round_ties_even().max(1.)),
            Self::Fast(h) => format!("{:.0}일 뒤 바닥", h / 24.),
            Self::Waste(r) => format!("리셋 때 ~{:.0}% 남음", r * 100.),
        }
    }
    fn fill(self, t: &mut Tile) {
        t.bg = self.color().into();
        t.fg = BG;
        t.accent = BG;
    }
}
fn forecast(l: Limit, now: i64, waste: bool) -> Option<Forecast> {
    let remain = l.remaining?;
    let span = l.span as f64;
    let left = (l.reset? - now) as f64;
    if left <= 0. || left > span {
        return None;
    }
    let elapsed = span - left;
    let rate = if elapsed > 0. {
        (1. - remain) / elapsed
    } else {
        0.
    };
    if elapsed >= 0.1 * span && 1. - remain >= 0.05 && rate > 0. && remain / rate < left * 0.9 {
        return Some(Forecast::Fast(remain / rate / 3600.));
    }
    let surplus = remain - rate * left;
    (waste && left <= 0.35 * span && surplus >= 0.3).then_some(Forecast::Waste(surplus))
}
fn login(header: &str) -> Tile {
    let mut t = tile(header, "로그인", "길게: 로그인", YELLOW);
    t.border = Some(YELLOW);
    t
}
pub fn render(llms: &[Llm], now: i64, grid: bool) -> Tiles {
    let mut p = blank();
    for (i, m) in llms.iter().take(3).enumerate() {
        let i = i as u8;
        if grid {
            for (row, label) in ["5H", "주간"].into_iter().enumerate() {
                let header = format!("{} {label}", m.name);
                let l = m.windows[row];
                let warning = forecast(l, now, row == 1);
                let mut t = if m.login {
                    login(&header)
                } else if l.remaining.is_none() {
                    tile(header, "-", "없음", m.color)
                } else {
                    tile(
                        header,
                        percent(l.remaining),
                        warning
                            .map(Forecast::message)
                            .unwrap_or_else(|| format!("리셋 {}", until(l.reset, now))),
                        m.color,
                    )
                };
                if let Some(f) = warning {
                    f.fill(&mut t);
                    t.accent = m.color;
                }
                t.ratio = l.remaining;
                p.insert(i + row as u8 * 5, t);
            }
            continue;
        }
        let b = m.binding();
        let warning = m
            .windows
            .into_iter()
            .enumerate()
            .filter_map(|(i, l)| forecast(l, now, i == 1))
            .min_by(|a, b| {
                let priority = |f: &Forecast| match f {
                    Forecast::Fast(h) => *h,
                    Forecast::Waste(_) => f64::INFINITY,
                };
                priority(a).total_cmp(&priority(b))
            });
        let mut t = tile(
            m.name,
            percent(b.and_then(|l| l.remaining)),
            b.map(|l| format!("리셋 {}", until(l.reset, now)))
                .unwrap_or_default(),
            m.color,
        );
        t.bars = ["5H", "주간"]
            .into_iter()
            .zip(m.windows)
            .map(|(label, l)| {
                (
                    label.into(),
                    l.remaining,
                    limit_color(l.remaining),
                    String::new(),
                )
            })
            .collect();
        if let Some(f) = warning {
            let c = f.color();
            t.accent = c;
            t.border = Some(c);
            t.bg = if c == RED { "#4a1d26" } else { "#4a3b14" }.into();
        } else if b.and_then(|l| l.remaining).is_some_and(|r| r < 0.15) {
            t.border = Some(RED);
        }
        p.insert(i, if m.login { login(m.name) } else { t });
        let header = format!("{} 페이스", m.name);
        let week = m.windows[1];
        let t = if let Some(f) = forecast(week, now, true) {
            let mut t = tile(
                header,
                if matches!(f, Forecast::Fast(_)) {
                    "바닥 예상"
                } else {
                    "남음 예상"
                },
                f.message(),
                m.color,
            );
            f.fill(&mut t);
            t
        } else if let Some(v) = pace(week, now) {
            let (tag, c) = if v > 10. {
                ("과속", RED)
            } else if v < -10. {
                ("여유", GREEN)
            } else {
                ("적정", YELLOW)
            };
            tile(header, tag, format!("시간 대비 {v:+.0}%p"), c)
        } else {
            tile(header, "-", "정보 없음", m.color)
        };
        p.insert(i + 5, t);
    }
    if grid {
        return p;
    }
    let ranked = llms
        .iter()
        .filter_map(|m| m.binding().map(|l| (m, l.remaining.unwrap())));
    if let Some((m, r)) = ranked.reduce(|a, b| if b.1 > a.1 { b } else { a }) {
        p.insert(
            3,
            tile(
                "지금 쓰기 좋은",
                m.name,
                format!("여유 {}", percent(Some(r))),
                m.color,
            ),
        );
    }
    if let Some((name, t)) = llms
        .iter()
        .flat_map(|m| {
            m.windows.into_iter().filter_map(|l| {
                l.reset
                    .filter(|t| *t > now && l.remaining.unwrap_or(0.) < 0.999)
                    .map(|t| (m.name, t))
            })
        })
        .min_by_key(|(_, t)| *t)
    {
        p.insert(4, tile("다음 리셋", until(Some(t), now), name, DIM));
    }
    let clock = DateTime::from_timestamp(now, 0)
        .map(|d| d.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default();
    p.insert(9, tile("갱신", clock, "30초마다", DIM));
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn status_line_cache_feeds_both_deck_views() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("claude_status.json");
        let at = 1_800_000_000;
        std::fs::write(
            &path,
            json!({"checked_at":at,"rate_limits":{
                "five_hour":{"used_percentage":20,"resets_at":at+600},
                "seven_day":{"used_percentage":42,"resets_at":at+86400}
            }})
            .to_string(),
        )
        .unwrap();
        let models = [cached_claude(&path, at)];
        let summary = render(&models, at, false);
        assert_eq!(summary[&0].title, "58%");
        assert_eq!(percent(summary[&0].bars[0].1), "80%");
        assert_eq!(percent(summary[&0].bars[1].1), "58%");
        let grid = render(&models, at, true);
        assert_eq!(grid[&0].title, "80%");
        assert_eq!(grid[&5].title, "58%");
        let stale = render(&[cached_claude(&path, at + 3601)], at + 3601, false);
        assert_eq!(stale[&0].title, "-");
    }

    #[test]
    fn quota_inputs_pace_recommendation_and_next_reset() {
        let now = 1_800_000_000;
        let m = fixtures(&json!({
            "claude":{"rate_limits":{
                "five_hour":{"used_percentage":"90","resets_at":now+3600},
                "seven_day":{"used_percentage":60,"resets_at":now+WEEK/2}
            }},
            "codex":{"rate_limit":{
                "primary_window":{"used_percent":40,"reset_at":now+4*86400},
                "secondary_window":{"used_percent":25,"reset_at":now+9000}
            }},
            "agy":{"status":"SUCCESS","command":{"data":{"groups":[
                {"name":"group one","buckets":[
                    {"window":"5h","remaining_fraction":0.5},
                    {"window":"weekly","remaining_fraction":0.95},
                    {"window":"5h","remaining_fraction":0.01,"disabled":true}]},
                {"name":"group two","buckets":[
                    {"window":"weekly","remaining_fraction":0.7},
                    {"window":"5h","remaining_fraction":0.9},
                    {"window":"5h","remaining_fraction":0.1,"reset_time":"invalid"},
                    {"window":"unknown","remaining_fraction":0.0}]}
            ]}}}
        }));
        let grid = render(&m, now, true);
        for (i, expected) in [
            (0, "10%"),
            (5, "40%"),
            (1, "75%"),
            (6, "60%"),
            (2, "50%"),
            (7, "70%"),
        ] {
            assert_eq!(grid[&i].title, expected);
        }
        let summary = render(&m, now, false);
        assert_eq!(summary[&3].title, "CODEX");
        assert_eq!(
            (&*summary[&4].title, &*summary[&4].sub),
            ("1h00m", "CLAUDE")
        );
        assert_eq!(summary[&5].sub, "2일 뒤 바닥");
        assert_eq!(summary[&7].sub, "정보 없음");
        assert_eq!(pace(m[0].windows[1], now).unwrap().round(), 10.);
    }

    #[test]
    fn codex_window_durations_override_position_and_skip_unknown_spans() {
        let weekly_only = codex(
            &json!({"rate_limit":{
                "primary_window":{"used_percent":42,"limit_window_seconds":WEEK},
                "secondary_window":null
            }}),
            true,
        );
        assert!(weekly_only.windows[0].remaining.is_none());
        assert_eq!(percent(weekly_only.windows[1].remaining), "58%");
        let live = codex(
            &json!({"rate_limit":{
                "primary_window":{"used_percent":25,"limit_window_seconds":FIVE},
                "secondary_window":{"used_percent":70,"limit_window_seconds":WEEK}
            }}),
            true,
        );
        assert_eq!(percent(live.windows[0].remaining), "75%");
        assert_eq!(percent(live.windows[1].remaining), "30%");
        let partial = codex(
            &json!({
                "primary":{"used_percent":50,"window_minutes":1440},
                "secondary":{"used_percent":100,"window_minutes":10080}
            }),
            false,
        );
        assert!(partial.windows[0].remaining.is_none());
        assert_eq!(percent(partial.windows[1].remaining), "0%");
    }

    #[test]
    fn codex_card_and_deck_share_a_sanitized_session_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let usage = CodexUsage::default();
        assert_eq!(usage.status(home), json!({"state":"missing"}));
        let sessions = home.join(".codex/sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        let at = Utc::now();
        let path = sessions.join("session.jsonl");
        std::fs::write(&path, json!({"timestamp":at,"payload":{
            "type":"token_count","rate_limits":{"limit_id":"codex",
            "primary":{"window_minutes":300,"used_percent":25,"resets_at":at.timestamp()+100},
            "secondary":{"window_minutes":10080,"used_percent":50,"resets_at":at.timestamp()-100}
        }}}).to_string()).unwrap();
        let models = collect(home, &json!({}), &usage);
        assert_eq!(render(&models, at.timestamp(), true)[&1].title, "75%");
        std::fs::remove_file(path).unwrap();
        assert_eq!(
            usage.status(home),
            json!({"state":"log","checked":at.timestamp(),"five":25.0,"week":null})
        );
        assert_eq!(
            collect(home, &json!({"codex":{"enabled":false}}), &usage).len(),
            1
        );
        assert_eq!(
            CodexUsage::default().status(home),
            json!({"state":"waiting"})
        );
    }

    #[test]
    fn codex_log_windows_and_older_resets() {
        let now = 1_800_000_000;
        let model = codex(
            &json!({"primary":{"used_percent":38,"resets_at":now-1},
            "secondary":{"used_percent":9,"resets_at":"2027-01-16T09:00:00+09:00"}}),
            false,
        );
        assert_eq!(percent(model.windows[1].remaining), "62%");
        assert_eq!(until(model.windows[1].reset, now), "리셋됨");
        assert_eq!(percent(model.windows[0].remaining), "91%");
        assert!(model.windows[0].reset.is_some());
    }

    #[test]
    fn forecast_respects_fast_and_waste_windows() {
        let now = 1_800_000_000;
        assert!(matches!(
            forecast(
                Limit {
                    remaining: Some(0.15),
                    reset: Some(now + WEEK / 2),
                    span: WEEK
                },
                now,
                true
            ),
            Some(Forecast::Fast(_))
        ));
        assert!(matches!(
            forecast(
                Limit {
                    remaining: Some(0.8),
                    reset: Some(now + WEEK / 4),
                    span: WEEK
                },
                now,
                true
            ),
            Some(Forecast::Waste(_))
        ));
        assert!(forecast(
            Limit {
                remaining: Some(0.8),
                reset: Some(now + FIVE / 4),
                span: FIVE
            },
            now,
            false
        )
        .is_none());
        assert!(forecast(
            Limit {
                remaining: Some(0.1),
                reset: Some(now - 1),
                span: FIVE
            },
            now,
            true
        )
        .is_none());
    }
}
