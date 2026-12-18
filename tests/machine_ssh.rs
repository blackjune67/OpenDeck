//! Machine SSH checks, host trust and the one-time key install over the dashboard API.
//!
//! Nothing here reaches a network or a real Mac: fake `ssh` and `ssh-keyscan` scripts come
//! first on PATH, HOME and TMPDIR are a temporary folder, and the deck is a fake vid/pid.
//! The fake ssh logs every argument and its environment so the tests can prove the
//! password never appears there.

use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const PASSWORD: &str = "right-pass-Q7x";
const WRONG: &str = "wrong-pass-Z9k";

/// A fake Mac network. Hosts by name:
/// - `ok.test`: answers with any key (as with a key in ~/.ssh/config or the agent)
/// - `key.test`: only OpenDeck's key once installed; the password is `PASSWORD`
/// - `nopass.test`: refuses password logins
/// - `new.test`, `alias.test` (10.0.0.5 port 2222): unknown until trusted
/// - `refused.test`, `gone.test`, `changed.test`, `linux.test`, `slow.test`
const FAKE_SSH: &str = r#"#!/bin/sh
D="$(cd "$(dirname "$0")/.." && pwd)"
{ printf 'ARGS'; for a in "$@"; do printf ' [%s]' "$a"; done; echo; } >> "$D/ssh.log"
env >> "$D/ssh.env"
key=; pub=yes; G=
while [ $# -gt 0 ]; do
  case "$1" in
    -G) G=1; shift ;;
    -T) shift ;;
    -i) key="$2"; shift 2 ;;
    -o) [ "$2" = PubkeyAuthentication=no ] && pub=no; shift 2 ;;
    --) shift; break ;;
    *) break ;;
  esac
done
host="$1"; shift
name="${host#*@}"
if [ -n "$G" ]; then
  case "$name" in
    alias.test) echo "hostname 10.0.0.5"; echo "port 2222" ;;
    hka.test) echo "hostname 10.0.0.7"; echo "port 22"; echo "hostkeyalias studio-key" ;;
    *) echo "hostname $name"; echo "port 22" ;;
  esac
  exit 0
fi
denied() { echo "$host: Permission denied (publickey,password,keyboard-interactive)." >&2; exit 255; }
case "$name" in
  refused.test) echo "ssh: connect to host $name port 22: Connection refused" >&2; exit 255 ;;
  gone.test) echo "ssh: Could not resolve hostname $name: nodename nor servname provided, or not known" >&2; exit 255 ;;
  changed.test) printf '@@@@@@@@\n@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @\n@@@@@@@@\nHost key verification failed.\n' >&2; exit 255 ;;
  slow.test) while [ ! -f "$D/release" ]; do sleep 0.05; done; echo "ssh: connect to host $name port 22: Operation timed out" >&2; exit 255 ;;
esac
case "$name" in
  new.test|alias.test|hka.test)
    if ! grep -q ssh-ed25519 "$HOME/.ssh/known_hosts" 2>/dev/null; then
      echo "No ED25519 host key is known for $name and you have requested strict checking." >&2
      echo "Host key verification failed." >&2
      exit 255
    fi ;;
esac
remote="$D/remote-$name"
mkdir -p "$remote"
if [ "$pub" = no ]; then
  [ "$name" = nopass.test ] && { echo "$host: Permission denied (publickey)." >&2; exit 255; }
  answer=$("$SSH_ASKPASS" "($host) Password:") || denied
  printf '%s\n' "$answer" >> "$D/answers"
  [ "$answer" = "right-pass-Q7x" ] || denied
  # Like sshd: the remote words are joined and read by the remote shell.
  cmd="$*"
  HOME="$remote" eval "$cmd"
  exit $?
fi
if [ "$name" = ok.test ] || [ "$name" = linux.test ] || [ "$name" = new.test ] || [ "$name" = alias.test ] || [ "$name" = hka.test ]; then
  :
elif [ -n "$key" ] && [ -f "$key.pub" ] && grep -qF "$(cut -d' ' -f2 "$key.pub")" "$remote/.ssh/authorized_keys" 2>/dev/null; then
  :
else
  denied
fi
script=$(cat)
if [ "$name" = linux.test ]; then
  case "$script" in *"exit 65"*) exit 65 ;; *) echo Linux; exit 0 ;; esac
fi
case "$script" in
  *"uname -s"*) printf 'Darwin\nStudio\n15.2\nApple M2\n17179869184\nno-mole\n' ;;
  *) printf '17179869184\n12\n40\n1000000000\n500000000\n1700000000\nnetwork\t1/2K 3/4K\n' ;;
esac
"#;

struct Rig {
    child: Child,
    dir: tempfile::TempDir,
    port: u16,
    config: PathBuf,
}

impl Rig {
    fn start(machines: Value) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        let home = dir.path().join("home");
        let tmp = dir.path().join("tmp");
        for d in [&bin, &home, &tmp] {
            std::fs::create_dir_all(d).unwrap();
        }
        // The host key the fake network shows, made with the real ssh-keygen in the temp folder.
        let hostkey = dir.path().join("hostkey");
        assert!(Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "host", "-f"])
            .arg(&hostkey)
            .status()
            .unwrap()
            .success());
        let scan = format!(
            "#!/bin/sh\nfor last; do :; done\ncut -d' ' -f1,2 '{}' | sed \"s/^/$last /\"\n",
            hostkey.with_extension("pub").display()
        );
        for (name, body) in [("ssh", FAKE_SSH), ("ssh-keyscan", scan.as_str())] {
            let path = bin.join(name);
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let port = TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let config = dir.path().join("config.json");
        std::fs::write(
            &config,
            json!({
                "dashboard_web": {"enabled": true, "port": port},
                "device": {"vid": 65535, "pid": 65535, "interface": 0},
                "machines": machines,
            })
            .to_string(),
        )
        .unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_opendeck"))
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("HOME", &home)
            .env("TMPDIR", &tmp)
            .env("CLAUDE_CONFIG_DIR", dir.path().join("claude"))
            .arg("--config")
            .arg(&config)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut first = String::new();
        BufReader::new(child.stdout.as_mut().unwrap())
            .read_line(&mut first)
            .unwrap();
        assert!(first.starts_with("dashboard: "), "{first}");
        Self {
            child,
            dir,
            port,
            config,
        }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        match ureq::post(&url).send_string(&body.to_string()) {
            Ok(r) => (r.status(), r.into_json().unwrap()),
            Err(ureq::Error::Status(code, r)) => (code, r.into_json().unwrap()),
            Err(e) => panic!("{path}: {e}"),
        }
    }

    fn check(&self, ssh: &str) -> Value {
        let (status, body) = self.post("/api/machines/check", json!({"ssh": ssh}));
        assert_eq!(status, 200, "{body}");
        body
    }

    /// Stops the binary and returns everything it printed.
    fn finish(mut self) -> (String, Self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let mut out = String::new();
        let _ = self.child.stdout.take().unwrap().read_to_string(&mut out);
        let _ = self.child.stderr.take().unwrap().read_to_string(&mut out);
        (out, self)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn fingerprint(rig: &Rig) -> String {
    let out = Command::new("ssh-keygen")
        .args(["-l", "-E", "sha256", "-f"])
        .arg(rig.dir.path().join("hostkey.pub"))
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .nth(1)
        .unwrap()
        .to_owned()
}

#[test]
fn each_failure_is_named_with_its_step() {
    let rig = Rig::start(json!([]));
    for (ssh, step, reason) in [
        ("-oProxyCommand=x", "address", "address"),
        ("a b", "address", "address"),
        ("june@refused.test", "server", "refused"),
        ("june@gone.test", "network", "unreachable"),
        ("june@changed.test", "host_key", "host_changed"),
        ("june@new.test", "host_key", "host_unknown"),
        ("june@key.test", "auth", "key_needed"),
        ("june@linux.test", "os", "not_mac"),
    ] {
        let answer = rig.check(ssh);
        assert_eq!(answer["ok"], false, "{ssh}");
        assert_eq!(
            (answer["step"].as_str(), answer["reason"].as_str()),
            (Some(step), Some(reason)),
            "{ssh}: {answer}"
        );
    }
    let unknown = rig.check("june@new.test");
    assert_eq!(unknown["fingerprint"], fingerprint(&rig));
    let changed = rig.check("june@changed.test");
    assert!(
        changed.get("fingerprint").is_none(),
        "a changed key offers no trust"
    );
    let ok = rig.check("june@ok.test");
    assert_eq!(ok["ok"], true);
    assert_eq!(
        ok["summary"],
        json!({"name":"Studio","macos":"15.2","cpu":"Apple M2","memory_gb":16.0})
    );
    let (_, mole) = rig.post(
        "/api/machines/check",
        json!({"ssh":"june@ok.test","mole":true}),
    );
    assert_eq!(mole["warning"], "mole_missing");
    // An address is never passed where ssh could read it as an option.
    assert!(!rig.file("ssh.log").contains("[-oProxyCommand=x]"));
}

#[test]
fn trust_adds_one_line_only_for_the_fingerprint_seen_and_never_replaces_a_key() {
    let rig = Rig::start(json!([]));
    let known = rig.home().join(".ssh/known_hosts");
    let fp = fingerprint(&rig);
    let (status, body) = rig.post(
        "/api/machines/trust",
        json!({"ssh":"june@new.test","fingerprint":"SHA256:other"}),
    );
    assert_eq!(
        (status, body["error"].as_str()),
        (409, Some("fingerprint_mismatch"))
    );
    assert!(!known.exists(), "nothing written for another fingerprint");
    let (status, body) = rig.post(
        "/api/machines/trust",
        json!({"ssh":"june@new.test","fingerprint":fp}),
    );
    assert_eq!(
        (status, body["added"].as_bool()),
        (200, Some(true)),
        "{body}"
    );
    let (_, again) = rig.post(
        "/api/machines/trust",
        json!({"ssh":"june@new.test","fingerprint":fp}),
    );
    assert_eq!(again["added"], false);
    let text = std::fs::read_to_string(&known).unwrap();
    assert_eq!(text.lines().count(), 1);
    assert!(text.starts_with("new.test ssh-ed25519 "), "{text}");
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&known).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(rig.check("june@new.test")["ok"], true);
    // An alias on another port is stored as ssh looks it up.
    let (status, _) = rig.post(
        "/api/machines/trust",
        json!({"ssh":"alias.test","fingerprint":fp}),
    );
    assert_eq!(status, 200);
    assert!(std::fs::read_to_string(&known)
        .unwrap()
        .contains("\n[10.0.0.5]:2222 ssh-ed25519 "));
    // A HostKeyAlias is the name ssh files the key under, without the port.
    let (status, _) = rig.post(
        "/api/machines/trust",
        json!({"ssh":"hka.test","fingerprint":fp}),
    );
    assert_eq!(status, 200);
    assert!(std::fs::read_to_string(&known)
        .unwrap()
        .contains("\nstudio-key ssh-ed25519 "));
    // A known_hosts that cannot be read is never taken for "no key on file".
    let before = std::fs::read(&known).unwrap();
    std::fs::set_permissions(&known, std::fs::Permissions::from_mode(0o200)).unwrap();
    let (status, body) = rig.post(
        "/api/machines/trust",
        json!({"ssh":"june@new.test","fingerprint":fp}),
    );
    std::fs::set_permissions(&known, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        (status, body["error"].as_str()),
        (500, Some("known_hosts_unreadable"))
    );
    assert_eq!(std::fs::read(&known).unwrap(), before);
}

#[test]
fn a_different_key_on_file_is_never_overwritten_even_when_hashed() {
    let rig = Rig::start(json!([]));
    let ssh_dir = rig.home().join(".ssh");
    std::fs::create_dir_all(&ssh_dir).unwrap();
    let known = ssh_dir.join("known_hosts");
    // Another key for new.test, hashed as HashKnownHosts writes it.
    let other = rig.dir.path().join("other");
    Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&other)
        .status()
        .unwrap();
    let pub_line = std::fs::read_to_string(other.with_extension("pub")).unwrap();
    let blob: Vec<_> = pub_line.split_whitespace().take(2).collect();
    std::fs::write(&known, format!("new.test {} {}\n", blob[0], blob[1])).unwrap();
    assert!(Command::new("ssh-keygen")
        .arg("-H")
        .arg("-f")
        .arg(&known)
        .output()
        .unwrap()
        .status
        .success());
    let _ = std::fs::remove_file(ssh_dir.join("known_hosts.old"));
    let before = std::fs::read(&known).unwrap();
    assert!(
        String::from_utf8_lossy(&before).starts_with("|1|"),
        "hashed"
    );
    let (status, body) = rig.post(
        "/api/machines/trust",
        json!({"ssh":"june@new.test","fingerprint":fingerprint(&rig)}),
    );
    assert_eq!(
        (status, body["error"].as_str()),
        (409, Some("host_changed"))
    );
    assert_eq!(std::fs::read(&known).unwrap(), before);
}

#[test]
fn the_password_installs_the_key_once_and_appears_nowhere() {
    let rig = Rig::start(json!([{"name":"Studio","ssh":"june@key.test"}]));
    assert_eq!(rig.check("june@key.test")["reason"], "key_needed");
    // Someone's key already there, its line not ended.
    let remote_ssh = rig.dir.path().join("remote-key.test/.ssh");
    std::fs::create_dir_all(&remote_ssh).unwrap();
    std::fs::write(
        remote_ssh.join("authorized_keys"),
        "ssh-ed25519 AAAAold old@mac",
    )
    .unwrap();
    let mut answers = Vec::new();
    // Wrong twice, then right: counted, then reset.
    for left in [2, 1] {
        let (status, body) = rig.post(
            "/api/machines/install-key",
            json!({"ssh":"june@key.test","password":WRONG}),
        );
        assert_eq!(status, 200);
        assert_eq!(
            (body["reason"].as_str(), body["left"].as_u64()),
            (Some("wrong_password"), Some(left)),
            "{body}"
        );
        answers.push(body);
    }
    for _ in 0..2 {
        let (status, body) = rig.post(
            "/api/machines/install-key",
            json!({"ssh":"june@key.test","password":PASSWORD}),
        );
        assert_eq!(status, 200);
        assert_eq!(
            (body["ok"].as_bool(), body["installed"].as_bool()),
            (Some(true), Some(true)),
            "{body}"
        );
        answers.push(body);
    }
    let public = std::fs::read_to_string(rig.home().join(".ssh/opendeck_ed25519.pub")).unwrap();
    let authorized = rig.file("remote-key.test/.ssh/authorized_keys");
    assert_eq!(
        authorized,
        format!("ssh-ed25519 AAAAold old@mac\n{public}"),
        "the old line kept, ours added once on its own line"
    );
    // The install was proven with OpenDeck's key, not any other way in.
    assert!(rig
        .file("ssh.log")
        .lines()
        .any(|l| l.contains("[-i]") && l.contains("[june@key.test] [/bin/bash]")));
    use std::os::unix::fs::PermissionsExt;
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&rig.home().join(".ssh/opendeck_ed25519")), 0o600);
    assert_eq!(
        mode(&rig.dir.path().join("remote-key.test/.ssh/authorized_keys")),
        0o600
    );
    // The askpass helper delivered exactly what was typed, each time.
    assert_eq!(
        rig.file("answers"),
        format!("{WRONG}\n{WRONG}\n{PASSWORD}\n{PASSWORD}\n")
    );
    // From now on the key is used, after the plain attempt.
    assert_eq!(rig.check("june@key.test")["ok"], true);
    let log = rig.file("ssh.log");
    let key_args = format!(
        "[-i] [{}]",
        rig.home().join(".ssh/opendeck_ed25519").display()
    );
    assert!(log.lines().any(|l| l.contains("[june@key.test]")
        && l.contains(&key_args)
        && l.contains("[IdentitiesOnly=yes]")));
    // The first try is exactly the command OpenDeck always ran, and a machine that already
    // worked never gets -i, even with OpenDeck's key present.
    let plain = |host: &str| {
        format!(
            "ARGS [-T] [-o] [BatchMode=yes] [-o] [ConnectTimeout=5] [--] [{host}] [/bin/bash] [-s]"
        )
    };
    let first = |host: &str| {
        rig.file("ssh.log")
            .lines()
            .find(|l| l.contains(&format!("[{host}]")))
            .unwrap()
            .to_owned()
    };
    assert_eq!(first("june@key.test"), plain("june@key.test"));
    assert_eq!(rig.check("june@ok.test")["ok"], true);
    assert_eq!(first("june@ok.test"), plain("june@ok.test"));
    assert!(log
        .lines()
        .chain(rig.file("ssh.log").lines())
        .filter(|l| l.contains("[june@ok.test]"))
        .all(|l| !l.contains("[-i]")));
    let config = std::fs::read_to_string(&rig.config).unwrap();
    let tmp_left = std::fs::read_dir(rig.dir.path().join("tmp"))
        .unwrap()
        .count();
    let (printed, rig) = rig.finish();
    for secret in [PASSWORD, WRONG] {
        for (place, text) in [
            ("ssh arguments", rig.file("ssh.log")),
            ("ssh environment", rig.file("ssh.env")),
            ("config", config.clone()),
            ("opendeck output", printed.clone()),
            ("responses", json!(answers).to_string()),
        ] {
            assert!(!text.contains(secret), "{secret} in {place}");
        }
    }
    assert!(rig.file("ssh.env").contains("SSH_ASKPASS_REQUIRE=force"));
    assert_eq!(tmp_left, 0, "the askpass folder is gone");
}

#[test]
fn three_wrong_passwords_wait_a_minute_and_a_blocked_password_login_offers_the_public_key() {
    let rig = Rig::start(json!([]));
    for _ in 0..3 {
        rig.post(
            "/api/machines/install-key",
            json!({"ssh":"june@key.test","password":WRONG}),
        );
    }
    let (_, locked) = rig.post(
        "/api/machines/install-key",
        json!({"ssh":"june@key.test","password":PASSWORD}),
    );
    assert_eq!(locked["reason"], "locked");
    assert!(locked["retry_after"].as_u64().unwrap() > 50);
    assert_eq!(
        rig.file("answers").lines().count(),
        3,
        "a locked attempt never asks"
    );
    let (_, blocked) = rig.post(
        "/api/machines/install-key",
        json!({"ssh":"june@nopass.test","password":PASSWORD}),
    );
    assert_eq!(blocked["reason"], "password_disabled");
    let public = std::fs::read_to_string(rig.home().join(".ssh/opendeck_ed25519.pub")).unwrap();
    assert_eq!(blocked["public_key"], public.trim());
    // An unknown host is trusted first: the install never answers a host key question.
    let (_, unknown) = rig.post(
        "/api/machines/install-key",
        json!({"ssh":"june@new.test","password":PASSWORD}),
    );
    assert_eq!(unknown["reason"], "host_unknown");
    assert_eq!(rig.file("answers").lines().count(), 3);
    assert!(rig
        .file("ssh.log")
        .lines()
        .filter(|l| l.contains("[PubkeyAuthentication=no]"))
        .all(|l| l.contains("[StrictHostKeyChecking=yes]")));
}

#[test]
fn a_slow_check_runs_alone_and_never_holds_up_other_requests() {
    let rig = Rig::start(json!([]));
    let port = rig.port;
    let slow = thread::spawn(move || {
        ureq::post(&format!("http://127.0.0.1:{port}/api/machines/check"))
            .send_string(r#"{"ssh":"slow.test"}"#)
            .unwrap()
            .into_json::<Value>()
            .unwrap()
    });
    // The fake ssh for slow.test waits until the test releases it.
    let started = Instant::now();
    while !rig.file("ssh.log").contains("[slow.test]") {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "slow check never started"
        );
        thread::sleep(Duration::from_millis(20));
    }
    for path in ["/api/status", "/api/settings", "/api/deck"] {
        ureq::get(&format!("http://127.0.0.1:{port}{path}"))
            .call()
            .unwrap();
    }
    let (status, busy) = rig.post("/api/machines/check", json!({"ssh":"ok.test"}));
    assert_eq!((status, busy["error"].as_str()), (409, Some("busy")));
    assert!(
        !slow.is_finished(),
        "all of the above answered while the check still ran"
    );
    std::fs::write(rig.dir.path().join("release"), "").unwrap();
    assert_eq!(slow.join().unwrap()["reason"], "unreachable");
}

#[test]
fn the_deck_shows_why_a_machine_is_off() {
    let rig = Rig::start(
        json!([{"name":"Studio","ssh":"june@refused.test"},{"name":"Air","ssh":"june@key.test"}]),
    );
    let dir = rig.dir.path().to_owned();
    let shot = |lang: &str| {
        let cfg = dir.join(format!("{lang}.json"));
        std::fs::write(
            &cfg,
            json!({"ui_lang": lang, "machines":[{"name":"Studio","ssh":"june@refused.test"},{"name":"Air","ssh":"june@key.test"},{"name":"Box","ssh":"june@linux.test"}]}).to_string(),
        )
        .unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_opendeck"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", dir.join("bin").display()),
            )
            .env("HOME", dir.join("home"))
            .env("TMPDIR", dir.join("tmp"))
            .args(["--config"])
            .arg(&cfg)
            .args(["--snapshot", "4"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let shot: Value = serde_json::from_slice(&out.stdout).unwrap();
        let keys = shot["keys"].as_array().unwrap().clone();
        (
            keys[0]["sub"].clone(),
            keys[1]["sub"].clone(),
            keys[2]["sub"].clone(),
        )
    };
    assert_eq!(
        shot("ko"),
        (
            json!("원격 로그인 꺼짐"),
            json!("키 필요"),
            json!("macOS 아님")
        )
    );
    assert_eq!(
        shot("en"),
        (
            json!("Remote Login off"),
            json!("Key needed"),
            json!("Not macOS")
        )
    );
}
