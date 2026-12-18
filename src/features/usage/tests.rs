//! `integrations/limits.rs`에서 옮긴 사용량 시험. 이름은 그대로 둔다.

use super::calculation::{forecast, pace, Forecast};
use super::model::{Limit, FIVE, WEEK};
use super::providers::{claude::cached as cached_claude, codex::parse as codex};
use super::render::{percent, until};
use super::*;
use chrono::Utc;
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
    let summary = summary(&models, at, Some(at), false).0;
    assert_eq!(summary[&0].title, "58%");
    assert_eq!(percent(summary[&0].bars[0].1), "80%");
    assert_eq!(percent(summary[&0].bars[1].1), "58%");
    let grid = grid(&models, at);
    assert_eq!(grid[&0].title, "80%");
    assert_eq!(grid[&5].title, "58%");
    let stale = super::summary(
        &[cached_claude(&path, at + 3601)],
        at + 3601,
        Some(at + 3601),
        false,
    )
    .0;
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
    let grid = grid(&m, now);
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
    let summary = summary(&m, now, Some(now), false).0;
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
    let usage = UsageService::default();
    assert_eq!(usage.codex_status(home), json!({"state":"missing"}));
    let sessions = home.join(".codex/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let at = Utc::now();
    let path = sessions.join("session.jsonl");
    std::fs::write(
        &path,
        json!({"timestamp":at,"payload":{
            "type":"token_count","rate_limits":{"limit_id":"codex",
            "primary":{"window_minutes":300,"used_percent":25,"resets_at":at.timestamp()+100},
            "secondary":{"window_minutes":10080,"used_percent":50,"resets_at":at.timestamp()-100}
        }}})
        .to_string(),
    )
    .unwrap();
    let models = usage.collect(home, &json!({}));
    assert_eq!(grid(&models, at.timestamp())[&1].title, "75%");
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        usage.codex_status(home),
        json!({"state":"log","checked":at.timestamp(),"five":25.0,"week":null})
    );
    assert_eq!(
        usage
            .collect(home, &json!({"codex":{"enabled":false}}))
            .len(),
        1
    );
    assert_eq!(
        UsageService::default().codex_status(home),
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

mod service {
    use super::super::fake::{self, Fake};
    use super::super::providers::{agy, codex};
    use super::super::*;
    use crate::util::now;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    static CODEX_CALLS: AtomicUsize = AtomicUsize::new(0);
    static AGY_CALLS: AtomicUsize = AtomicUsize::new(0);

    fn codex_source(_: &std::path::Path) -> codex::Sample {
        CODEX_CALLS.fetch_add(1, Ordering::SeqCst);
        // 덱과 웹 요청이 겹치도록 느리게 끝난다.
        std::thread::sleep(Duration::from_millis(100));
        codex::Sample {
            model: codex::parse(&json!({"primary":{"used_percent":75}}), false),
            checked: now(),
            live: true,
        }
    }

    fn agy_source(target: &str) -> agy::Sample {
        AGY_CALLS.fetch_add(1, Ordering::SeqCst);
        agy::Sample {
            target: target.into(),
            fetched: std::time::Instant::now(),
            model: agy::parse(&json!({}), true, false),
            checked: now(),
            state: "login",
        }
    }

    #[test]
    fn deck_and_web_share_one_lookup_and_skip_disabled_services() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        std::fs::create_dir(home.join(".codex")).unwrap();
        let service = UsageService::with_sources(codex_source, agy_source);
        let off = json!({"codex":{"enabled":false}});
        assert_eq!(service.collect(home, &off).len(), 1, "Claude only");
        assert_eq!(CODEX_CALLS.load(Ordering::SeqCst), 0);
        assert_eq!(AGY_CALLS.load(Ordering::SeqCst), 0);

        let cfg = json!({"agy":{"enabled":true,"host":"build-mac"}});
        let (deck, web) = std::thread::scope(|s| {
            let deck = s.spawn(|| service.collect(home, &cfg));
            let web = s.spawn(|| service.codex_status(home));
            (deck.join().unwrap(), web.join().unwrap())
        });
        assert_eq!(CODEX_CALLS.load(Ordering::SeqCst), 1, "one shared lookup");
        assert_eq!(
            deck.iter().map(|m| m.id).collect::<Vec<_>>(),
            [ProviderId::CLAUDE, ProviderId::CODEX, ProviderId::AGY]
        );
        assert_eq!(web["state"], "live");
        // 기간 정보가 없는 옛 형식은 primary가 주간이다.
        assert_eq!(web["week"], 75.0);

        // 같은 대상은 캐시를 쓰고, 대상이 바뀌면 다시 조회한다.
        assert_eq!(AGY_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(service.agy_status("build-mac"), json!({"state":"login"}));
        assert_eq!(AGY_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(service.agy_status(""), json!({"state":"login"}));
        assert_eq!(AGY_CALLS.load(Ordering::SeqCst), 2);
        // 상태 경로는 다른 공급자를 조회하지 않는다.
        assert_eq!(CODEX_CALLS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn display_order_follows_registration_not_completion() {
        let llms = fake::collect(vec![
            Fake::new("slow", "SLOW").with_delay(80),
            Fake::new("fast", "FAST"),
            Fake::new("mid", "MID").with_delay(30),
        ]);
        let names: Vec<_> = llms.iter().map(|m| m.name).collect();
        assert_eq!(names, ["SLOW", "FAST", "MID"]);
    }

    #[test]
    fn login_commands_are_assembled_by_their_provider() {
        let service = UsageService::default();
        let cfg = |host: &str| json!({"agy":{"enabled":true,"host":host}});
        for host in ["", "local", " local "] {
            assert_eq!(
                service.login_command(ProviderId::AGY, &cfg(host)).unwrap(),
                r#"PATH="$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH" agy"#
            );
        }
        assert_eq!(
            service
                .login_command(ProviderId::AGY, &cfg("me@build mac"))
                .unwrap(),
            r#"ssh -t -- 'me@build mac' 'PATH="$HOME/.local/bin:/opt/homebrew/bin:$PATH" agy'"#
        );
        assert_eq!(
            service.login_command(ProviderId::AGY, &json!({"agy":{"host":"x"}})),
            None,
            "disabled"
        );
        for id in [
            ProviderId::CLAUDE,
            ProviderId::CODEX,
            ProviderId::new("kimi"),
        ] {
            assert_eq!(service.login_command(id, &cfg("")), None);
        }
    }

    #[test]
    fn config_keys_match_the_providers_that_read_settings() {
        assert_eq!(CONFIG_KEYS, ["agy", "codex"]);
    }
}
