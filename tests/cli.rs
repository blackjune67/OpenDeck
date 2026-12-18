//! 실행 파일 단위 CLI 계약. 실제 계정·네트워크 없이 임시 HOME과 설정만 쓴다.

use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Sandbox {
    dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn file(&self, name: &str, body: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, body).unwrap();
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_opendeck"))
            .args(args)
            .current_dir(self.dir.path())
            .env("HOME", self.dir.path())
            .env("CLAUDE_CONFIG_DIR", self.dir.path().join("claude"))
            .env("TZ", "Asia/Seoul")
            .output()
            .unwrap()
    }

    fn fails(&self, args: &[&str], message: &str) {
        let out = self.run(args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert_eq!(
            stderr.lines().count(),
            1,
            "{args:?}: one line, got {stderr}"
        );
        assert!(stderr.contains(message), "{args:?}: {stderr}");
    }

    fn snapshot(&self, args: &[&str]) -> Value {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn help_wins_only_when_it_comes_before_an_error() {
    let s = Sandbox::new();
    for args in [&["--help"][..], &["-h"], &["--help", "--bogus"]] {
        let out = s.run(args);
        assert!(out.status.success(), "{args:?}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.starts_with("opendeck [--config PATH]"), "{stdout}");
        assert!(stdout.contains("opendeck --claude-statusline"));
    }
    s.fails(&["--bogus", "--help"], "unknown argument --bogus");
}

#[test]
fn arguments_are_validated_in_order() {
    let s = Sandbox::new();
    // 없앤 작업 현황(3)과 워크트리(16)는 다른 미지원 번호와 같다.
    for page in ["3", "5", "16"] {
        s.fails(&["--snapshot", page], "invalid snapshot page");
    }
    s.fails(&["--snapshot", "x"], "invalid snapshot page");
    s.fails(&["--snapshot"], "invalid snapshot page");
    s.fails(&["--config"], "--config requires a path");
    s.fails(&["--fixture"], "--fixture requires a path");
    s.fails(
        &["--snapshot", "6", "--view", "nope"],
        "invalid market view",
    );
    for page in ["1", "2", "0"] {
        s.fails(
            &["--snapshot", page, "--view", "top"],
            "--view requires --snapshot 6",
        );
    }
    s.fails(&["--view", "top"], "--view requires --snapshot 6");
    for page in ["0", "4", "17"] {
        s.fails(
            &["--snapshot", page, "--fixture", "missing.json"],
            "--fixture requires snapshot page 1, 2, or 6",
        );
    }
    // 인자 검사가 설정 파일 읽기보다 먼저다.
    let bad = s.file("bad.json", "{");
    s.fails(
        &["--config", path(&bad), "--snapshot", "4", "--fixture", "x"],
        "--fixture requires snapshot page",
    );
    // status line은 단독 인자일 때만 바로 실행한다.
    s.fails(
        &["--claude-statusline", "--help"],
        "unknown argument --claude-statusline",
    );
    s.fails(
        &["--snapshot", "0", "--claude-statusline-pass"],
        "unknown argument --claude-statusline-pass",
    );
}

#[test]
fn invalid_config_files_fail_with_one_line() {
    let s = Sandbox::new();
    let bad = s.file("bad.json", "{\n  \"ui_lang\": \n");
    s.fails(
        &["--config", path(&bad), "--snapshot", "0"],
        "invalid JSON in",
    );
    let array = s.file("array.json", "[]");
    s.fails(
        &["--config", path(&array), "--snapshot", "0"],
        "config must be a JSON object",
    );
    let fixture_dir = s.dir.path().join("dir.json");
    std::fs::create_dir(&fixture_dir).unwrap();
    let ko = s.file("ko.json", r#"{"ui_lang":"ko"}"#);
    let out = s.run(&[
        "--config",
        path(&ko),
        "--snapshot",
        "1",
        "--fixture",
        path(&fixture_dir),
    ]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn missing_config_uses_defaults() {
    let s = Sandbox::new();
    // 설정이 없으면 덱 언어는 시스템 언어를 따른다. 테스트는 언어를 가정하지 않고,
    // 빈 설정과 같은 화면이 나오는지 본다.
    let keys = &s.snapshot(&["--config", "absent.json", "--snapshot", "0"])["keys"];
    let empty = s.file("empty.json", "{}");
    let defaults = &s.snapshot(&["--config", path(&empty), "--snapshot", "0"])["keys"];
    assert_eq!(keys.as_array().unwrap().len(), 14);
    assert_eq!(
        keys.as_array().unwrap()[..10],
        defaults.as_array().unwrap()[..10],
        "home keys match an empty config"
    );
    assert!(
        ["요약", "Summary"].contains(&keys[0]["title"].as_str().unwrap()),
        "{}",
        keys[0]
    );
}

#[test]
fn settings_removed_for_doing_nothing_are_ignored() {
    let s = Sandbox::new();
    let old = s.file(
        "old.json",
        r#"{"screensaver_min":10,"screensaver_scene":"fire","aquarium_fish":14,
            "sound":{"enabled":true,"volume":0.6},"flow":{"enabled":true},"higgsfield":{"enabled":true}}"#,
    );
    let empty = s.file("empty.json", "{}");
    // 시계 칸은 실행 시각에 따라 바뀌므로 홈은 키 1~10만, 요약은 시각을 고정한 fixture로 비교한다.
    let home = |cfg: &Path| {
        s.snapshot(&["--config", path(cfg), "--snapshot", "0"])["keys"]
            .as_array()
            .unwrap()[..10]
            .to_vec()
    };
    assert_eq!(home(&old), home(&empty));
    let usage = s.file("usage.json", r#"{"now":1800000000}"#);
    let summary = |cfg: &Path| {
        s.snapshot(&[
            "--config",
            path(cfg),
            "--snapshot",
            "1",
            "--fixture",
            path(&usage),
        ])
    };
    assert_eq!(summary(&old), summary(&empty));
}

#[test]
fn all_ten_quotes_survive_home_assignments_and_navigation_shortcuts() {
    let s = Sandbox::new();
    let quotes: Vec<_> = (1..=10)
        .map(|i| json!({"name":format!("Q{i}"),"code":i.to_string(),"price":"100","change":1.0}))
        .collect();
    let market = s.file("market.json", &json!({"quotes":quotes}).to_string());
    for assignments in [
        json!({}),
        json!({"btn:7":"none","btn:8":"none","btn:11":"volume_up"}),
    ] {
        let config = json!({"ui_lang":"ko","profiles":{"active":"A","items":[{
            "id":"A","assignments":assignments,
            "home_pages":[["summary","stocks","machines","","","","","page_next","up",""]]
        }]}});
        let cfg = s.file("config.json", &config.to_string());
        let shot = s.snapshot(&[
            "--config",
            path(&cfg),
            "--snapshot",
            "6",
            "--fixture",
            path(&market),
        ]);
        for (i, quote) in quotes.iter().enumerate() {
            assert_eq!(shot["keys"][i]["header"], quote["name"]);
        }
        assert_eq!(shot["keys"][11]["title"], "홈");
        assert_eq!(shot["keys"][11]["header"], "3/3 페이지");
        assert!(shot["wide"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line[0] == "1/6"));
    }
}

#[test]
fn snapshots_render_fixtures_in_both_languages() {
    let s = Sandbox::new();
    let ko = s.file("ko.json", r#"{"ui_lang":"ko"}"#);
    let en = s.file("en.json", r#"{"ui_lang":"en"}"#);
    let usage = s.file(
        "usage.json",
        &json!({
            "now": 1800000000,
            "claude": {"rate_limits": {"five_hour": {"used_percentage": 20, "resets_at": 1800003600}}},
            "codex": {"primary": {"used_percent": 70, "resets_at": 1800086400}},
            "agy": {"status":"SUCCESS","command":{"data":{"groups":[{"name":"demo","buckets":[
                {"window":"5h","remaining_fraction":0.75},{"window":"weekly","remaining_fraction":0.5}
            ]}]}}}
        })
        .to_string(),
    );
    let market = s.file(
        "market.json",
        r#"{"now":1800000000,"quotes":null,"indices":[],"breadth":[0,0]}"#,
    );
    for (cfg, home, date) in [(&ko, "요약", "01월 15일"), (&en, "Summary", "Jan 15")] {
        let keys = &s.snapshot(&["--config", path(cfg), "--snapshot", "0"])["keys"];
        assert_eq!(keys[0]["title"], home);
        let shot = s.snapshot(&[
            "--config",
            path(cfg),
            "--snapshot",
            "1",
            "--fixture",
            path(&usage),
        ]);
        let keys = shot["keys"].as_array().unwrap();
        assert_eq!(keys.len(), 14);
        for (i, key) in keys.iter().enumerate() {
            assert_eq!(key["slot"], format!("btn:{i}"));
            assert_eq!(key["image"], false);
        }
        assert_eq!(keys[0]["header"], "CLAUDE");
        assert_eq!(keys[0]["title"], "80%");
        assert_eq!(keys[1]["title"], "30%");
        assert_eq!(keys[2]["title"], "50%");
        // 1800000000 = 2027-01-15 17:00 KST
        assert_eq!(shot["wide"][0][0], "17:00");
        assert_eq!(shot["wide"][1][0], date);
        assert_eq!(shot["wide"].as_array().unwrap().len(), 2);
        let shot = s.snapshot(&[
            "--config",
            path(cfg),
            "--snapshot",
            "2",
            "--fixture",
            path(&usage),
        ]);
        assert_eq!(shot["keys"].as_array().unwrap().len(), 14);
        for view in ["top", "kosdaq", "movers", "portfolio", "sectors", "macro"] {
            let shot = s.snapshot(&[
                "--config",
                path(cfg),
                "--snapshot",
                "6",
                "--view",
                view,
                "--fixture",
                path(&market),
            ]);
            assert_eq!(shot["keys"].as_array().unwrap().len(), 14, "{view}");
        }
    }
    let ko_limits = s.snapshot(&[
        "--config",
        path(&ko),
        "--snapshot",
        "2",
        "--fixture",
        path(&usage),
    ]);
    let en_limits = s.snapshot(&[
        "--config",
        path(&en),
        "--snapshot",
        "2",
        "--fixture",
        path(&usage),
    ]);
    assert_ne!(ko_limits, en_limits);
}

#[test]
fn market_snapshot_ids_ignore_live_rotation() {
    let sandbox = Sandbox::new();
    let cfg = sandbox.file(
        "config.json",
        r#"{"ui_lang":"ko","market":{"enabled":true,"views":["portfolio"]}}"#,
    );
    let fixture = sandbox.file("market.json", r#"{"quotes":[]}"#);
    let mut args = vec![
        "--config",
        path(&cfg),
        "--snapshot",
        "6",
        "--fixture",
        path(&fixture),
    ];
    assert_eq!(sandbox.snapshot(&args)["keys"][0]["header"], "코스피 상위");
    args.extend(["--view", "macro"]);
    assert_eq!(
        sandbox.snapshot(&args)["keys"][0]["header"],
        "환율·원자재·금리"
    );
}
