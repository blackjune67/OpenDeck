//! Agent session collection and presentation.

use crate::{
    deck::{blank, tile, Tiles, BG, DIM, GREEN, YELLOW},
    util::*,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    process::Command,
};

#[derive(Clone, Debug)]
pub struct Session {
    pub data: Value,
    pub remote: Option<String>,
}
impl Session {
    fn kind(&self) -> Option<&'static str> {
        match text(&self.data["agent"]) {
            "claude-code" => Some("C"),
            "codex" => Some("X"),
            "antigravity" => Some("A"),
            _ => None,
        }
    }
    pub fn priority(&self) -> u8 {
        match text(&self.data["status"]) {
            "blocked" | "error" if self.data["top"] != false => 0,
            "done" if self.data["top"] != false => 1,
            "working" => 2,
            _ => 3,
        }
    }
    pub fn id(&self) -> String {
        format!(
            "{}:{}",
            self.remote.as_deref().unwrap_or("local"),
            text(&self.data["id"])
        )
    }
}
#[derive(Clone, Debug)]
pub struct Group {
    pub name: String,
    pub sessions: Vec<Session>,
}
impl Group {
    pub fn counts(&self, acked: &HashSet<String>) -> [usize; 4] {
        let mut counts = [0; 4];
        for s in &self.sessions {
            let p = s.priority() as usize;
            counts[if p < 2 && acked.contains(&s.id()) {
                3
            } else {
                p
            }] += 1;
        }
        counts
    }
    pub fn target(&self, step: usize) -> Session {
        let mut ordered: Vec<_> = self.sessions.iter().collect();
        ordered.sort_by_key(|s| s.priority());
        ordered[step % ordered.len()].clone()
    }
}
fn recent(d: &Value) -> bool {
    number(&d["updated"]).is_some_and(|t| now() as f64 - t <= 86400.)
}
fn local(home: &Path) -> Vec<Session> {
    std::fs::read_dir(home.join(".cache/d200/agents"))
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension().is_none_or(|e| e != "json") {
                return None;
            }
            let bytes = std::fs::read(&path).ok()?;
            let d: Value = serde_json::from_slice(&bytes).ok()?;
            let pid = d["pid"]
                .as_i64()
                .and_then(|p| i32::try_from(p).ok())
                .filter(|p| *p > 0)?;
            let alive = unsafe { libc::kill(pid, 0) } == 0;
            if !alive || !recent(&d) {
                // Hooks replace files atomically. Preserve any update observed since reading.
                if std::fs::read(&path).is_ok_and(|current| current == bytes) {
                    let _ = std::fs::remove_file(path);
                }
                return None;
            }
            Some(Session {
                data: d,
                remote: None,
            })
        })
        .collect()
}
fn remote(target: &str) -> Vec<Session> {
    const SCAN: &str = r#"
ps -axo pid=
printf '\0'
for p in "$HOME"/.cache/d200/agents/*.json; do
  [ -f "$p" ] || continue
  cat -- "$p"
  printf '\0'
done
"#;
    let Some(data) = output(host(Some(target), SCAN, 15)) else {
        return vec![];
    };
    let mut records = data.split('\0');
    let pids: HashSet<i64> = records
        .next()
        .unwrap_or("")
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect();
    records
        .filter_map(|record| {
            let d: Value = serde_json::from_str(record).ok()?;
            (recent(&d) && d["pid"].as_i64().is_some_and(|p| pids.contains(&p))).then_some(
                Session {
                    data: d,
                    remote: Some(target.into()),
                },
            )
        })
        .collect()
}
pub fn collect(home: &Path, cfg: &Value) -> Vec<Group> {
    let hosts = cfg["hooks"]
        .get("hosts")
        .map(list)
        .unwrap_or(&[Value::Null]);
    group(
        hosts
            .iter()
            .flat_map(|v| match v.as_str() {
                Some(h) => remote(h),
                None => local(home),
            })
            .collect(),
    )
}
pub fn group(mut sessions: Vec<Session>) -> Vec<Group> {
    sessions.sort_by(|a, b| {
        number(&a.data["started"])
            .unwrap_or_default()
            .total_cmp(&number(&b.data["started"]).unwrap_or_default())
    });
    let mut groups = BTreeMap::<String, Vec<_>>::new();
    for s in sessions
        .into_iter()
        .filter(|s| s.kind().is_some() && s.data["id"].is_string())
    {
        let project = s.data["project"]
            .as_str()
            .filter(|p| !p.is_empty())
            .unwrap_or("?");
        let name = match &s.remote {
            Some(h) => format!("{project} · {}", s.data["host"].as_str().unwrap_or(h)),
            None => project.into(),
        };
        groups.entry(name).or_default().push(s);
    }
    let mut groups: Vec<_> = groups
        .into_iter()
        .map(|(name, sessions)| Group { name, sessions })
        .collect();
    sort(&mut groups, &HashSet::new());
    groups
}
pub fn sort(groups: &mut [Group], acked: &HashSet<String>) {
    groups.sort_by_key(|g| {
        let c = g.counts(acked);
        std::cmp::Reverse((c[0], c[1], c[2]))
    });
}
pub fn totals(groups: &[Group], acked: &HashSet<String>) -> [usize; 4] {
    groups.iter().fold([0; 4], |mut acc, g| {
        for (a, b) in acc.iter_mut().zip(g.counts(acked)) {
            *a += b;
        }
        acc
    })
}
pub fn summary(groups: &[Group], acked: &HashSet<String>, blink: bool) -> crate::deck::Tile {
    let [attention, done, working, _] = totals(groups, acked);
    let (title, sub, color) = if attention > 0 {
        (format!("결정 {attention}"), "눌러서 이동", YELLOW)
    } else if done > 0 {
        (format!("완료 {done}"), "눌러서 이동", GREEN)
    } else {
        return tile("스튜디오", "ON", format!("작업 {working}"), GREEN);
    };
    let mut t = tile("스튜디오", title, sub, color);
    if blink {
        t.bg = color.into();
        t.accent = BG;
        t.fg = BG;
    } else {
        t.border = Some(color);
    }
    t
}
pub fn render(groups: &[Group], acked: &HashSet<String>, blink: bool) -> Tiles {
    let mut p = blank();
    for (i, g) in groups.iter().take(10).enumerate() {
        let [attention, done, working, _] = g.counts(acked);
        let mut mix = BTreeMap::new();
        for s in &g.sessions {
            *mix.entry(s.kind().unwrap()).or_insert(0) += 1;
        }
        let mix = mix
            .iter()
            .map(|(k, n)| format!("{k}{n}"))
            .collect::<Vec<_>>()
            .join(" ");
        let (title, color) = if attention > 0 {
            (format!("결정 {attention}"), YELLOW)
        } else if done > 0 {
            (format!("완료 {done}"), GREEN)
        } else if working > 0 {
            (format!("작업 {working}"), "#7aa2f7")
        } else {
            ("대기".into(), DIM)
        };
        let mut t = tile(&g.name, title, format!("{mix} · 실행 {working}"), color);
        t.raw_header = true;
        if blink && (attention + done) > 0 {
            t.bg = color.into();
            t.fg = BG;
            t.accent = BG;
        } else if color != DIM {
            t.border = Some(color);
        }
        p.insert(i as u8, t);
    }
    p
}
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
pub fn focus(s: &Session) -> bool {
    focus_command(s).is_some_and(|mut cmd| output(run(&mut cmd, "", 10)).is_some())
}

fn focus_command(s: &Session) -> Option<Command> {
    if s.remote.is_some() {
        return None;
    }
    let bundle = text(&s.data["bundle"]);
    let tty = text(&s.data["tty"]);
    let cwd = text(&s.data["cwd"]);
    if !matches!(tty, "" | "??" | "-") {
        let dev = format!("/dev/{}", escape(tty));
        if bundle == "com.googlecode.iterm2" {
            let script = format!(
                r#"tell application "iTerm2"
activate
repeat with w in windows
 repeat with t in tabs of w
  repeat with s in sessions of t
   if tty of s is "{dev}" then
    select t
    select s
    set index of w to 1
    return
   end if
  end repeat
 end repeat
end repeat
end tell"#
            );
            let mut cmd = Command::new("osascript");
            cmd.args(["-e", &script]);
            return Some(cmd);
        }
        if bundle == "com.apple.Terminal" {
            let script = format!(
                r#"tell application "Terminal"
activate
repeat with w in windows
 repeat with t in tabs of w
  if tty of t is "{dev}" then
   set selected of t to true
   set index of w to 1
   return
  end if
 end repeat
end repeat
end tell"#
            );
            let mut cmd = Command::new("osascript");
            cmd.args(["-e", &script]);
            return Some(cmd);
        }
    }
    if bundle.is_empty() {
        return None;
    }
    let mut cmd = Command::new("open");
    cmd.args(["-b", bundle]);
    let lower = bundle.to_lowercase();
    if !cwd.is_empty()
        && (bundle.contains("VSCode")
            || lower.contains("vscodium")
            || lower.contains("cursor")
            || bundle.starts_with("com.todesktop."))
    {
        cmd.args(["--", cwd]);
    }
    Some(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn local_windows_use_application_specific_focus_commands() {
        for (bundle, expected) in [
            ("com.apple.Terminal", "set selected of t to true"),
            ("com.googlecode.iterm2", "select s"),
        ] {
            let session = Session {
                data: json!({"bundle":bundle,"tty":"ttys004"}),
                remote: None,
            };
            let cmd = focus_command(&session).unwrap();
            assert_eq!(cmd.get_program(), "osascript");
            let script = cmd.get_args().nth(1).unwrap().to_str().unwrap();
            assert!(script.contains(expected));
            assert!(script.contains("/dev/ttys004"));
        }
        for bundle in [
            "com.microsoft.VSCode",
            "com.todesktop.230313mzl4w4u92",
            "com.vscodium",
        ] {
            let local = Session {
                data: json!({"bundle":bundle,"cwd":"/project with spaces"}),
                remote: None,
            };
            assert_eq!(
                focus_command(&local)
                    .unwrap()
                    .get_args()
                    .collect::<Vec<_>>(),
                ["-b", bundle, "--", "/project with spaces"]
            );
            assert!(focus_command(&Session {
                remote: Some("remote".into()),
                ..local
            })
            .is_none());
        }
        let app = Session {
            data: json!({"bundle":"com.mitchellh.ghostty","cwd":"/project"}),
            remote: None,
        };
        assert_eq!(
            focus_command(&app).unwrap().get_args().collect::<Vec<_>>(),
            ["-b", "com.mitchellh.ghostty"]
        );
    }

    #[test]
    fn unchanged_hook_records_group_and_focus_each_status() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".cache/d200/agents");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |i, status: &str, time: i64| {
            std::fs::write(dir.join(format!("{i}.json")),json!({
            "id":format!("claude-{i}"),"project":"repo","agent":"claude-code","status":status,"updated":time,"started":i,
            "pid":std::process::id(),"top":true,"bundle":"com.apple.Terminal","tty":"ttys004"
        }).to_string()).unwrap()
        };
        for (i, status) in ["idle", "working", "blocked", "done", "error"]
            .into_iter()
            .enumerate()
        {
            write(i, status, now());
        }
        write(5, "working", now() - 86401);
        std::fs::write(dir.join("broken.json"), "{").unwrap();
        let groups = collect(tmp.path(), &json!({}));
        assert!(!dir.join("5.json").exists());
        assert!(dir.join("broken.json").exists());
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].counts(&HashSet::new()), [2, 1, 1, 1]);
        let order: Vec<_> = (0..5)
            .map(|i| {
                groups[0].target(i).data["status"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(order, ["blocked", "error", "done", "working", "idle"]);
        let screen = render(&groups, &HashSet::new(), false);
        assert_eq!(screen[&0].title, "결정 2");
        assert_eq!(screen[&0].sub, "C5 · 실행 1");
    }
}
