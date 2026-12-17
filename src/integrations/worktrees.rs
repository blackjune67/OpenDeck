//! Worktree and studio integration.

use crate::{
    deck::{blank, tile, Align, Tiles, Wide, BG, DIM, GREEN, RED, YELLOW},
    util::*,
};
use serde_json::Value;
use std::{cmp::Reverse, path::Path, process::Command};

#[derive(Clone, Debug)]
pub struct Worktree {
    pub path: String,
    repo: String,
    name: String,
    branch: String,
    dirty: usize,
    age: Option<f64>,
    base: String,
    ahead: Option<u64>,
    agents: Vec<Value>,
}
impl Worktree {
    /// 다른 모듈의 테스트가 정리 가능(병합됨·깨끗함) 여부만 정해 만든다.
    #[cfg(test)]
    pub(crate) fn sample(path: &str, removable: bool) -> Self {
        Self {
            path: path.into(),
            repo: String::new(),
            name: path.into(),
            branch: String::new(),
            dirty: usize::from(!removable),
            age: None,
            base: String::new(),
            ahead: Some(0),
            agents: vec![],
        }
    }
    fn state(&self) -> usize {
        if self.agents.iter().any(|a| a["status"] == "working") {
            3
        } else if self.dirty > 0 {
            0
        } else if self.ahead == Some(0) {
            1
        } else if self.age.is_some_and(|h| h >= 72.) {
            2
        } else {
            4
        }
    }
    pub fn can_remove(&self) -> bool {
        self.state() == 1 && self.agents.is_empty()
    }
    fn age_text(&self) -> String {
        match self.age {
            None => "-".into(),
            Some(h) if h >= 48. => format!("{:.0}일", h / 24.),
            Some(h) => format!("{h:.0}시간"),
        }
    }
}
const STATES: [&str; 5] = ["방치", "정리 가능", "오래됨", "작업", "정상"];
const COLORS: [&str; 5] = [YELLOW, GREEN, "#ff9e64", "#7aa2f7", DIM];
fn target(cfg: &Value) -> Option<&str> {
    cfg["studio"]["host"]
        .as_str()
        .map(str::trim)
        .filter(|s| !matches!(s.to_lowercase().as_str(), "" | "localhost" | "local"))
}
fn agent(t: &Value) -> bool {
    matches!(text(&t["agent"]), "claude-code" | "codex" | "antigravity")
}
fn terms(cfg: &Value) -> Vec<Value> {
    list(&json(host(target(cfg), "herdr-core ls --json", 15))["terminals"]).to_vec()
}

const SCAN: &str = r#"
gitat() { git -C "$d" "$@" 2>/dev/null; }
shopt -s nullglob
IFS=
for pattern in "$@"; do
  case "$pattern" in '~/'*) pattern="$HOME/${pattern:2}";; esac
  for d in $pattern/; do
    d=${d%/}
    [ -f "$d/.git" ] || continue
    base=
    for b in origin/main main origin/master master; do
      if gitat rev-parse --verify --quiet "$b" >/dev/null; then base=$b; break; fi
    done
    ahead=
    [ -z "$base" ] || ahead=$(gitat rev-list --count "$base..HEAD")
    printf '%s\0' "$d" "$(gitat rev-parse --abbrev-ref HEAD)" "$(gitat status --porcelain | awk 'NF{n++} END{print n+0}')" "$(gitat log -1 --format=%ct)" "$base" "$ahead"
  done
done
"#;
pub fn collect(cfg: &Value) -> Option<Vec<Worktree>> {
    let globs = list(&cfg["studio"]["worktree_globs"]);
    if globs.is_empty() || (target(cfg).is_none() && cfg["studio"]["enabled"] != true) {
        return None;
    }
    let patterns = globs
        .iter()
        .filter_map(Value::as_str)
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ");
    let records = output(host(target(cfg), &format!("set -- {patterns}\n{SCAN}"), 60))?;
    let terms = terms(cfg);
    let parts = records.split_terminator('\0').collect::<Vec<_>>();
    let mut result: Vec<_> = parts
        .as_chunks::<6>()
        .0
        .iter()
        .map(|v| {
            let p = Path::new(v[0]);
            let name = |p: &Path| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            };
            Worktree {
                path: v[0].into(),
                repo: p.parent().map(name).unwrap_or_default(),
                name: name(p),
                branch: v[1].into(),
                dirty: v[2].parse().unwrap_or(0),
                age: v[3].parse::<i64>().ok().map(|t| (now() - t) as f64 / 3600.),
                base: v[4].into(),
                ahead: v[5].parse().ok(),
                agents: terms
                    .iter()
                    .filter(|t| agent(t) && text(&t["cwd"]).starts_with(v[0]))
                    .cloned()
                    .collect(),
            }
        })
        .collect();
    result.sort_by(|a, b| {
        (a.state(), Reverse(a.dirty), &a.repo, &a.name).cmp(&(
            b.state(),
            Reverse(b.dirty),
            &b.repo,
            &b.name,
        ))
    });
    Some(result)
}
pub fn open(w: &Worktree, cfg: &Value, home: &Path) -> bool {
    let mut cmd = Command::new(home.join(".local/bin/herdr-app"));
    cmd.arg("do");
    if let Some(a) = w.agents.first() {
        let addr = text(&a["address"]);
        let addr = target(cfg)
            .map(|h| format!("{h}/{addr}"))
            .unwrap_or_else(|| addr.into());
        cmd.args(["agent.focus", "--terminal", &addr]);
    } else {
        cmd.args(["tab.new", "--name", &w.name, "--folder", &w.path]);
        let tower = text(&cfg["studio"]["tower_space"]);
        // The Herdr app accepts the tower's ID; resolve it against the current window list.
        if !tower.is_empty() {
            let data = json(run(
                Command::new(home.join(".local/bin/herdr-app")).args(["ls"]),
                "",
                10,
            ));
            if let Some(id) = list(&data["spaces"])
                .iter()
                .find(|w| {
                    w["name"] == tower
                        && match target(cfg) {
                            Some(h) => w["machine"] == h,
                            None => w["machine"].is_null() || w["machine"] == "",
                        }
                })
                .and_then(|w| w["id"].as_str())
            {
                cmd.args(["--space", id]);
            }
        }
    }
    let out = output(run(&mut cmd, "", 15));
    let _ = run(Command::new("open").args(["-a", "Herdr"]), "", 10);
    out.is_some_and(|x| x.contains("\"ok\": true") || x.contains("\"ok\":true"))
}
fn outcome(out: anyhow::Result<std::process::Output>) -> (bool, String) {
    match out {
        Ok(o) => (
            o.status.success(),
            String::from_utf8_lossy(if o.stderr.is_empty() {
                &o.stdout
            } else {
                &o.stderr
            })
            .trim()
            .chars()
            .take(200)
            .collect(),
        ),
        Err(e) => (false, e.to_string()),
    }
}
pub fn remove(w: &Worktree, cfg: &Value) -> (bool, String) {
    if !w.can_remove() {
        return (false, "정리 가능 상태가 아님".into());
    }
    let path = shell_quote(&w.path);
    outcome(host(
        target(cfg),
        &format!("git -C {path} worktree remove {path}"),
        60,
    ))
}
fn pick<'a>(
    terms: &'a [Value],
    root: &str,
    repo: &str,
    lead: &str,
    addr: &str,
) -> Option<&'a Value> {
    terms
        .iter()
        .filter(|t| t["state"] == "live" && agent(t) && !text(&t["address"]).contains('/'))
        .filter_map(|t| {
            let cwd = text(&t["cwd"]).trim_end_matches('/');
            let rank = if !cwd.is_empty()
                && (cwd == root.trim_end_matches('/') || cwd.rsplit('/').next() == Some(repo))
            {
                0
            } else if !lead.is_empty() && t["name"] == lead {
                1
            } else if !addr.is_empty() && t["address"] == addr {
                2
            } else {
                return None;
            };
            Some(((rank, t["status"] == "working"), t))
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, t)| t)
}
pub fn ask(w: &Worktree, cfg: &Value) -> (bool, String) {
    let base = if w.base.is_empty() { "없음" } else { &w.base };
    let ahead = w.ahead.map(|a| a.to_string()).unwrap_or_else(|| "?".into());
    let message=format!("[D200 워크트리 정리 요청] {} (브랜치 {}, 커밋 안 한 변경 {}개, 기준 {base} 대비 앞선 커밋 {ahead}개, 마지막 커밋 {} 전). 상태를 확인하고 필요한 커밋·머지·정리를 진행해줘. 삭제나 되돌릴 수 없는 작업은 실행 전에 나에게 먼저 확인받아줘.",w.path,w.branch,w.dirty,w.age_text());
    let message = shell_quote(&message);
    let common = output(host(
        target(cfg),
        &format!(
            "git -C {} rev-parse --path-format=absolute --git-common-dir",
            shell_quote(&w.path)
        ),
        15,
    ))
    .unwrap_or_default();
    let root = common.strip_suffix("/.git").unwrap_or(&w.path);
    let terms = terms(cfg);
    let studio = &cfg["studio"];
    if let Some(t) = pick(
        &terms,
        root,
        &w.repo,
        studio["cleanup_lead"]
            .as_str()
            .unwrap_or("worktree-lead-claude"),
        text(&studio["lead_pane"]),
    ) {
        let addr = text(&t["address"]);
        let (ok, result) = outcome(host(
            target(cfg),
            &format!("herdr-core send {} {message}", shell_quote(addr)),
            60,
        ));
        let label = text(&t["where"])
            .split(" / ")
            .last()
            .filter(|s| !s.is_empty())
            .or_else(|| t["name"].as_str())
            .unwrap_or(addr);
        return (
            ok,
            if ok {
                format!("{label}({addr}) 에게 보냄")
            } else {
                result
            },
        );
    }
    let suffix = w
        .name
        .to_ascii_lowercase()
        .chars()
        .take(18)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>();
    let name = format!(
        "wt-cleanup-{suffix}-{}",
        chrono::Local::now().format("%H%M")
    );
    let (ok,result)=outcome(host(target(cfg),&format!("herdr-core run --bg --no-parent --json --name {} --cwd {} --label purpose=wt-cleanup -- claude {message}",shell_quote(&name),shell_quote(root)),60));
    let reply: Value = serde_json::from_str(&result).unwrap_or_default();
    (
        ok,
        if ok {
            format!(
                "새 세션 {} 에서 정리 시작",
                reply["address"].as_str().unwrap_or(&name)
            )
        } else {
            result
        },
    )
}
fn short(s: &str, n: usize) -> String {
    use std::sync::LazyLock;
    static DATE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"-20\d{6}$").unwrap());
    static HASH: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[0-9a-f]{12,}").unwrap());
    let s = DATE.replace(s, "");
    let s = HASH.replace_all(&s, |m: &regex::Captures<'_>| m[0][..6].to_owned());
    let s = s.as_ref();
    if s.chars().count() <= n {
        s.into()
    } else {
        s.chars().take(n - 1).chain(['…']).collect()
    }
}
pub fn render(items: Option<&[Worktree]>, armed: Option<(&str, bool)>) -> Tiles {
    let mut p = blank();
    let Some(items) = items else {
        p.insert(0, tile("워크트리", "-", "스튜디오 연결 안 됨", RED));
        return p;
    };
    for (i, w) in items.iter().take(10).enumerate() {
        let state = w.state();
        let info = if w.dirty > 0 {
            format!("변경 {}", w.dirty)
        } else {
            format!(
                "앞섬 {}",
                w.ahead.map(|a| a.to_string()).unwrap_or_else(|| "?".into())
            )
        };
        let mut t = if let Some((_, remove)) = armed.filter(|(path, _)| *path == w.path) {
            let mut t = tile(
                short(&w.repo, 16),
                if remove { "삭제?" } else { "총괄 지시?" },
                "한 번 더 누르면 실행",
                BG,
            );
            t.bg = RED.into();
            t.fg = BG;
            t
        } else {
            let mut t = tile(
                short(&w.repo, 16),
                STATES[state],
                format!("{} · {info}", short(&w.name, 14)),
                COLORS[state],
            );
            t.bg = "#1f2233".into();
            t.border = Some(COLORS[state]);
            t
        };
        t.raw_header = true;
        t.header_fg = Some(if t.bg == RED { BG } else { "#e6e9f5" });
        p.insert(i as u8, t);
    }
    p
}
pub fn summary(items: Option<&[Worktree]>) -> Wide {
    let mut wide = Wide::default();
    wide.push("워크트리", 24, 30, 26., "#bb9af7", Align::Left);
    if let Some(items) = items {
        wide.push(
            items.len().to_string(),
            24,
            100,
            96.,
            "#e6e9f5",
            Align::Left,
        );
        let mut counts = [0; 5];
        for w in items {
            counts[w.state()] += 1;
        }
        let mut y = 46;
        for (i, count) in counts
            .into_iter()
            .take(4)
            .enumerate()
            .filter(|(_, n)| *n > 0)
        {
            wide.push("●", 190, y, 18., COLORS[i], Align::Left);
            wide.push(
                format!("{} {count}", STATES[i]),
                212,
                y,
                24.,
                "#c0caf5",
                Align::Left,
            );
            y += 34;
        }
    } else {
        wide.push("연결 안 됨", 24, 100, 40., RED, Align::Left);
    }
    wide.push("눌러서 워크트리 보기", 24, 172, 19., DIM, Align::Left);
    wide
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cleanup_target_matches_reference_priority() {
        let terms = json!([
            {"address":"remote/t2","state":"live","agent":"claude-code","cwd":"/root/project"},
            {"address":"p","state":"live","agent":"codex","cwd":"/root/project","status":"working"},
            {"address":"q","state":"live","agent":"antigravity","cwd":"/elsewhere/project","status":"idle"},
            {"address":"lead","state":"live","agent":"codex","name":"fallback"},
            {"address":"fixed","state":"live","agent":"codex"}
        ]);
        let terms = list(&terms);
        assert_eq!(
            pick(terms, "/root/project", "project", "fallback", "fixed").unwrap()["address"],
            "q"
        );
        assert_eq!(
            pick(terms, "/root/other", "other", "fallback", "fixed").unwrap()["address"],
            "lead"
        );
        assert_eq!(
            pick(terms, "/root/other", "other", "absent", "fixed").unwrap()["address"],
            "fixed"
        );
        assert!(pick(terms, "/root/other", "other", "absent", "missing").is_none());
    }

    #[test]
    fn linked_worktrees_are_classified_and_removal_leaves_branch() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let trees = tmp.path().join("linked");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&trees).unwrap();
        let git = |path: &Path, args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(path)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        git(&repo, &["init", "-b", "main"]);
        git(
            &repo,
            &[
                "-c",
                "user.name=Rust test",
                "-c",
                "user.email=rust-test@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "initial",
            ],
        );
        for (name, branch) in [
            ("dirty tree", "dirty"),
            ("ready", "ready"),
            ("ahead", "ahead"),
        ] {
            git(
                &repo,
                &[
                    "worktree",
                    "add",
                    "-b",
                    branch,
                    trees.join(name).to_str().unwrap(),
                ],
            );
        }
        std::fs::write(trees.join("dirty tree/untracked"), "dirty").unwrap();
        git(
            &trees.join("ahead"),
            &[
                "-c",
                "user.name=Rust test",
                "-c",
                "user.email=rust-test@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "ahead",
            ],
        );
        let cfg = json!({"studio":{"enabled":true,"host":"local","worktree_globs":[format!("{}/*",trees.display())]}});
        let mut items = collect(&cfg).unwrap();
        assert_eq!(
            items.iter().map(Worktree::state).collect::<Vec<_>>(),
            [0, 1, 4]
        );
        assert!(!remove(&items[0], &cfg).0);
        assert!(!remove(&items[2], &cfg).0);
        assert!(remove(&items[1], &cfg).0);
        git(&repo, &["show-ref", "--verify", "refs/heads/ready"]);
        items[2].age = Some(72.);
        assert_eq!(items[2].state(), 2);
        items[0]
            .agents
            .push(json!({"status":"working","address":"t1"}));
        assert_eq!(items[0].state(), 3);
        assert!(!items[0].can_remove());
    }
}
