//! SSH to other Macs: running a script, naming why a connection failed, trusting a new
//! host key, and installing OpenDeck's own public key with a password typed once.
//!
//! Every connection first runs exactly the command OpenDeck always used. Only when that
//! fails with `Permission denied` and OpenDeck's key exists does it retry once with
//! `-i ~/.ssh/opendeck_ed25519 -o IdentitiesOnly=yes`. Which way worked is remembered per
//! host for this process, so polling does not connect twice. (Giving `-i` up front would drop
//! the default `~/.ssh/id_*` keys a machine may already rely on.)
//!
//! The password never reaches the config, a log, a response, an argument or the environment:
//! ssh asks `SSH_ASKPASS` (this binary in [`askpass`] mode), which reads it once from a Unix
//! socket in a 0700 temporary folder that only the same user may connect to.

use crate::util::{run, shell_quote};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{Read, Write},
    os::unix::{
        fs::{OpenOptionsExt, PermissionsExt},
        net::UnixListener,
    },
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, LazyLock, Mutex,
    },
    time::{Duration, Instant},
};

/// OpenDeck's own key, relative to the home folder.
pub const KEY: &str = ".ssh/opendeck_ed25519";
/// The environment variable that turns this binary into ssh's password helper. It holds the
/// socket path, never the password.
pub const ASKPASS_ENV: &str = "OPENDECK_ASKPASS";
/// Prefix of the askpass socket folders in the temporary directory.
const ASKPASS_DIR: &str = "opendeck-askpass-";
/// Time limit of one check or key install.
pub const LIMIT: u64 = 25;
const WRONG_LIMIT: u32 = 3;
const LOCK: Duration = Duration::from_secs(60);

/// Why a connection failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Address,
    Unreachable,
    Timeout,
    Refused,
    HostUnknown,
    HostChanged,
    KeyNeeded,
    NotMac,
    Unreadable,
    Failed,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Unreachable => "unreachable",
            Self::Timeout => "timeout",
            Self::Refused => "refused",
            Self::HostUnknown => "host_unknown",
            Self::HostChanged => "host_changed",
            Self::KeyNeeded => "key_needed",
            Self::NotMac => "not_mac",
            Self::Unreadable => "unreadable",
            Self::Failed => "failed",
        }
    }

    /// The check step that failed.
    pub fn step(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Unreachable | Self::Timeout => "network",
            Self::Refused => "server",
            Self::HostUnknown | Self::HostChanged => "host_key",
            Self::KeyNeeded => "auth",
            Self::NotMac => "os",
            Self::Unreadable => "status",
            Self::Failed => "connect",
        }
    }

    /// The deck's one-line cause under `OFF` (Korean; `translations.json` has English).
    pub fn short(self) -> &'static str {
        match self {
            Self::Address => "주소 확인",
            Self::Unreachable | Self::Timeout => "응답 없음",
            Self::Refused => "원격 로그인 꺼짐",
            Self::HostUnknown => "호스트 확인 필요",
            Self::HostChanged => "호스트 키 바뀜",
            Self::KeyNeeded => "키 필요",
            Self::NotMac => "macOS 아님",
            Self::Unreadable => "상태 읽기 실패",
            Self::Failed => "연결 안 됨",
        }
    }
}

/// Names the cause of an ssh failure from its error output. A changed host key is checked
/// before an unknown one: ssh reports both lines when the key changed.
pub fn classify(stderr: &str) -> Reason {
    let s = stderr.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| s.contains(w));
    if has(&["remote host identification has changed"]) {
        Reason::HostChanged
    } else if has(&["host key verification failed", "host key is known"]) {
        Reason::HostUnknown
    } else if has(&["connection refused"]) {
        Reason::Refused
    } else if has(&[
        "could not resolve hostname",
        "operation timed out",
        "connection timed out",
        "no route to host",
        "network is unreachable",
        "host is down",
    ]) {
        Reason::Unreachable
    } else if has(&["permission denied", "too many authentication failures"]) {
        Reason::KeyNeeded
    } else {
        Reason::Failed
    }
}

/// An ssh destination OpenDeck will pass on: `user@host`, `host` or a config alias. No
/// spaces, quotes, control characters or a leading `-`.
pub fn valid_address(ssh: &str) -> bool {
    !ssh.is_empty()
        && ssh.len() <= 255
        && !ssh.starts_with('-')
        && !ssh
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '\\' | '`'))
}

/// The ssh exit status for its own errors, as opposed to the remote command's.
fn ssh_error(out: &Output) -> Option<Reason> {
    (out.status.code() == Some(255)).then(|| classify(&String::from_utf8_lossy(&out.stderr)))
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Hosts that answered only with OpenDeck's key (`true`) or without it (`false`).
static MODE: LazyLock<Mutex<HashMap<String, bool>>> = LazyLock::new(Default::default);

fn command(host: &str, key: Option<&Path>, remote: &[&str]) -> Command {
    let mut cmd = Command::new("ssh");
    cmd.args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=5"]);
    if let Some(key) = key {
        cmd.arg("-i").arg(key).args(["-o", "IdentitiesOnly=yes"]);
    }
    cmd.arg("--").arg(host).args(remote);
    cmd
}

/// Runs `input` with `/bin/bash -s` on `host` within `timeout` seconds in all: first as before
/// (or with OpenDeck's key when only that worked for this host), then, if that login was
/// refused, once the other way (see the module notes).
pub fn exec(host: &str, input: &str, timeout: u64) -> Result<Output> {
    let key = home().map(|h| h.join(KEY)).filter(|k| k.is_file());
    let deadline = Instant::now() + Duration::from_secs(timeout);
    // Which way to try first: as before, unless this host is known to take only OpenDeck's key.
    let first = key.is_some() && MODE.lock().unwrap().get(host) == Some(&true);
    let out = attempt(host, input, key.as_deref().filter(|_| first), timeout)?;
    remember(host, &out, first);
    // The other way, once, only for a refused login before anything ran (empty stdout): a
    // script that ran and then printed "Permission denied" (a cleanup, say) never runs twice.
    let left = deadline.saturating_duration_since(Instant::now()).as_secs();
    if (first || key.is_some())
        && left > 0
        && out.stdout.is_empty()
        && ssh_error(&out) == Some(Reason::KeyNeeded)
    {
        let retry = attempt(host, input, key.as_deref().filter(|_| !first), left)?;
        remember(host, &retry, !first);
        return Ok(retry);
    }
    Ok(out)
}

fn attempt(host: &str, input: &str, key: Option<&Path>, timeout: u64) -> Result<Output> {
    run(
        &mut command(host, key, &["/bin/bash", "-s"]),
        input,
        timeout,
    )
}

/// Remembers the way that logged in; forgets it when that way was refused.
fn remember(host: &str, out: &Output, dedicated: bool) {
    let mut mode = MODE.lock().unwrap();
    match ssh_error(out) {
        None => {
            mode.insert(host.into(), dedicated);
        }
        Some(Reason::KeyNeeded) => {
            mode.remove(host);
        }
        Some(_) => {}
    }
}

const CHECK: &str = r#"export PATH="$HOME/.local/bin:/opt/homebrew/bin:$PATH"
uname -s
[ "$(uname -s)" = Darwin ] || exit 0
scutil --get ComputerName 2>/dev/null || hostname
sw_vers -productVersion
sysctl -n machdep.cpu.brand_string 2>/dev/null || sysctl -n hw.model
sysctl -n hw.memsize
if command -v mo >/dev/null 2>&1; then echo mole; else echo no-mole; fi
"#;

fn failure(reason: Reason, detail: &str) -> Value {
    json!({"ok": false, "step": reason.step(), "reason": reason.code(), "detail": detail})
}

/// The last meaningful line of ssh's error output, for "what ssh said".
fn last_line(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty() && !l.starts_with("@@@") && !l.starts_with("**"))
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect()
}

/// `POST /api/machines/check`: connects as the deck would and says what is missing.
/// `{ok, step, reason, detail, fingerprint?, summary?, warning?}`.
pub fn check(ssh: &str, mole: bool) -> Value {
    check_by(ssh, mole, None, Instant::now() + Duration::from_secs(LIMIT))
}

/// A check that ends by `deadline`, with only `key` when one is given (after an install).
fn check_by(ssh: &str, mole: bool, key: Option<&Path>, deadline: Instant) -> Value {
    if !valid_address(ssh) {
        return failure(Reason::Address, "");
    }
    let left = |at_most: u64| {
        deadline
            .saturating_duration_since(Instant::now())
            .as_secs()
            .min(at_most)
    };
    let out = match key {
        None => exec(ssh, CHECK, left(LIMIT)),
        Some(key) => attempt(ssh, CHECK, Some(key), left(LIMIT)),
    };
    let out = match out {
        Ok(out) => out,
        Err(err) => return failure(Reason::Timeout, &err.to_string()),
    };
    if let Some(reason) = ssh_error(&out) {
        let mut answer = failure(reason, &last_line(&out.stderr));
        if reason == Reason::HostUnknown && left(15) > 0 {
            if let Ok(found) = scan(ssh, left(15)) {
                answer["fingerprint"] = json!(found.fingerprint);
                answer["key_type"] = json!(found.kind);
            }
        }
        return answer;
    }
    if key.is_some() {
        MODE.lock().unwrap().insert(ssh.into(), true);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<_> = text.lines().map(str::trim).collect();
    match lines.first() {
        Some(&"Darwin") => {}
        Some(os) if !os.is_empty() => return failure(Reason::NotMac, os),
        _ => return failure(Reason::Unreadable, &last_line(&out.stderr)),
    }
    let (Some(name), Some(version), Some(cpu), Some(memory), Some(tools)) = (
        lines.get(1),
        lines.get(2),
        lines.get(3),
        lines.get(4).and_then(|m| m.parse::<f64>().ok()),
        lines.get(5),
    ) else {
        return failure(Reason::Unreadable, &last_line(&out.stderr));
    };
    let mut answer = json!({
        "ok": true, "step": "done", "reason": null, "detail": "",
        "summary": {
            "name": name, "macos": version, "cpu": cpu,
            "memory_gb": (memory / 1_073_741_824.).round(),
        },
    });
    if mole && *tools != "mole" {
        answer["warning"] = json!("mole_missing");
    }
    answer
}

/// A host key as `ssh-keyscan` printed it.
#[derive(Debug, PartialEq)]
pub struct HostKey {
    /// The `known_hosts` host field: `name`, or `[name]:port` off port 22.
    pub pattern: String,
    pub kind: String,
    pub blob: String,
    pub fingerprint: String,
}

/// The real host name and port ssh would use for this destination (aliases, `Port`), and
/// the name its host key is filed under (`HostKeyAlias` when set).
fn resolve(ssh: &str) -> Result<(String, u16, Option<String>)> {
    let out = run(Command::new("ssh").args(["-G", "--", ssh]), "", 10)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(' ').map(str::trim))
    };
    let host = field("hostname").context("ssh -G gave no hostname")?;
    let port = field("port").and_then(|p| p.parse().ok()).unwrap_or(22);
    if !valid_address(host) || host.contains('@') {
        bail!("unusable hostname");
    }
    let alias = field("hostkeyalias").filter(|a| !a.is_empty() && *a != "none");
    if alias.is_some_and(|a| !valid_address(a)) {
        bail!("unusable host key alias");
    }
    Ok((host.into(), port, alias.map(str::to_owned)))
}

/// Host key types in the order ssh itself prefers them (keyscan names RSA keys `ssh-rsa`).
const KINDS: [&str; 5] = [
    "ssh-ed25519",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
    "ssh-rsa",
];

/// SHA256 fingerprint of one public key, as `ssh-keygen -l` prints it.
fn fingerprint(kind: &str, blob: &str) -> Result<String> {
    let out = run(
        Command::new("ssh-keygen").args(["-l", "-E", "sha256", "-f", "-"]),
        &format!("{kind} {blob}\n"),
        10,
    )?;
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .find(|w| w.starts_with("SHA256:"))
        .map(str::to_owned)
        .context("no fingerprint")
}

/// Scans the host's public key over the network, without trusting anything.
pub fn scan(ssh: &str, timeout: u64) -> Result<HostKey> {
    let (host, port, alias) = resolve(ssh)?;
    let out = run(
        Command::new("ssh-keyscan")
            .args(["-T", "5", "-p", &port.to_string(), "--"])
            .arg(&host),
        "",
        timeout,
    )?;
    let text = String::from_utf8_lossy(&out.stdout);
    let keys: Vec<(&str, &str)> = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (_, kind, blob) = (f.next()?, f.next()?, f.next()?);
            let base64 = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=');
            blob.chars().all(base64).then_some((kind, blob))
        })
        .collect();
    let (kind, blob) = KINDS
        .iter()
        .find_map(|want| keys.iter().find(|(k, _)| k == want))
        .copied()
        .context("no host key")?;
    Ok(HostKey {
        // ssh looks a HostKeyAlias up as written, without the port.
        pattern: if let Some(alias) = alias {
            alias
        } else if port == 22 {
            host.clone()
        } else {
            format!("[{host}]:{port}")
        },
        kind: kind.into(),
        blob: blob.into(),
        fingerprint: fingerprint(kind, blob)?,
    })
}

/// What `known_hosts` already says about a host: `ssh-keygen -F` also finds hashed lines.
/// A file that cannot be read is an error, never "no key on file".
fn known(pattern: &str, file: &Path) -> Result<Vec<(String, String)>> {
    if !file.exists() {
        return Ok(Vec::new());
    }
    let out = run(
        Command::new("ssh-keygen")
            .arg("-F")
            .arg(pattern)
            .arg("-f")
            .arg(file),
        "",
        10,
    )?;
    // 0: found, 1 with nothing said: not found; anything else (255, unreadable): an error.
    match out.status.code() {
        Some(0) => {}
        Some(1) if out.stdout.is_empty() && out.stderr.is_empty() => return Ok(Vec::new()),
        _ => bail!("ssh-keygen -F: {}", last_line(&out.stderr)),
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<_> = l.split_whitespace().collect();
            // [marker] hosts type key [comment]
            let at = usize::from(f.first()?.starts_with('@'));
            Some((f.get(at + 1)?.to_string(), f.get(at + 2)?.to_string()))
        })
        .collect())
}

/// `POST /api/machines/trust`: adds the host key to `~/.ssh/known_hosts` only when a new scan
/// gives the fingerprint the person saw, and only when no other key is on file for the host.
/// Existing lines are never changed.
pub fn trust(ssh: &str, seen: &str, home: &Path) -> (u16, Value) {
    if !valid_address(ssh) {
        return (400, json!({"error": "address"}));
    }
    let key = match scan(ssh, 15) {
        Ok(key) => key,
        Err(_) => return (502, json!({"error": "scan_failed"})),
    };
    if key.fingerprint != seen {
        return (
            409,
            json!({"error": "fingerprint_mismatch", "fingerprint": key.fingerprint}),
        );
    }
    let file = home.join(".ssh/known_hosts");
    let Ok(on_file) = known(&key.pattern, &file) else {
        return (500, json!({"error": "known_hosts_unreadable"}));
    };
    if on_file
        .iter()
        .any(|(k, b)| *k == key.kind && *b == key.blob)
    {
        return (200, json!({"ok": true, "added": false}));
    }
    if !on_file.is_empty() {
        return (409, json!({"error": "host_changed"}));
    }
    match append_known(
        &file,
        &format!("{} {} {}\n", key.pattern, key.kind, key.blob),
    ) {
        Ok(()) => (200, json!({"ok": true, "added": true})),
        Err(_) => (500, json!({"error": "write_failed"})),
    }
}

fn ensure_ssh_dir(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn append_known(file: &Path, line: &str) -> Result<()> {
    ensure_ssh_dir(file.parent().unwrap())?;
    let ends_open = std::fs::read(file).is_ok_and(|d| !d.is_empty() && !d.ends_with(b"\n"));
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(file)?;
    if ends_open {
        f.write_all(b"\n")?;
    }
    f.write_all(line.as_bytes())?;
    Ok(())
}

/// OpenDeck's public key, made first if it does not exist (ed25519, no passphrase).
pub fn public_key(home: &Path) -> Result<String> {
    let key = home.join(KEY);
    if !key.is_file() {
        ensure_ssh_dir(key.parent().unwrap())?;
        let out = run(
            Command::new("ssh-keygen")
                .args(["-q", "-t", "ed25519", "-N", "", "-C", "opendeck", "-f"])
                .arg(&key),
            "",
            15,
        )?;
        if !out.status.success() {
            bail!("ssh-keygen failed");
        }
    }
    let text = std::fs::read_to_string(key.with_extension("pub"))?;
    let line = text.trim();
    let mut f = line.split_whitespace();
    match (f.next(), f.next()) {
        (Some("ssh-ed25519"), Some(blob))
            if blob
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=')) =>
        {
            Ok(line.into())
        }
        _ => bail!("unexpected public key"),
    }
}

/// Wrong passwords per host: count and the time of the last one.
static WRONG: LazyLock<Mutex<HashMap<String, (u32, Instant)>>> = LazyLock::new(Default::default);

/// Overwrites a secret in place before it is dropped. Best effort: earlier copies the
/// allocator or the JSON parser made are out of reach.
pub fn wipe(secret: &mut String) {
    // SAFETY: zero bytes keep the string valid UTF-8.
    for b in unsafe { secret.as_bytes_mut() } {
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    secret.clear();
}

/// Removes askpass folders a crashed run left behind.
pub fn sweep_askpass() {
    let Ok(dir) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in dir.flatten() {
        let stale = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(LIMIT * 2));
        if stale && entry.file_name().to_string_lossy().starts_with(ASKPASS_DIR) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// A one-time password server for the askpass helper: one connection from the same user,
/// within the time limit, then the socket and its folder are gone.
struct Askpass {
    dir: tempfile::TempDir,
    asked: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
    stop: Arc<AtomicBool>,
}

impl Askpass {
    fn start(mut password: String) -> Result<Self> {
        let dir = tempfile::Builder::new().prefix(ASKPASS_DIR).tempdir()?;
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))?;
        let listener = UnixListener::bind(dir.path().join("s"))?;
        listener.set_nonblocking(true)?;
        let asked = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, halt) = (asked.clone(), stop.clone());
        let worker = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(LIMIT);
            while Instant::now() < deadline && !halt.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut conn, _)) => {
                        if same_user(&conn) {
                            flag.store(true, Ordering::SeqCst);
                            let _ = conn.set_nonblocking(false);
                            let _ = conn.write_all(password.as_bytes());
                            break;
                        }
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
            wipe(&mut password);
        });
        Ok(Self {
            dir,
            asked,
            worker: Some(worker),
            stop,
        })
    }

    fn socket(&self) -> PathBuf {
        self.dir.path().join("s")
    }
}

impl Drop for Askpass {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn same_user(conn: &std::os::unix::net::UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: getpeereid only writes the two out values for a valid socket.
    let ok = unsafe { libc::getpeereid(conn.as_raw_fd(), &mut uid, &mut gid) } == 0;
    // SAFETY: getuid has no preconditions.
    ok && uid == unsafe { libc::getuid() }
}

/// ssh's password helper: this binary started with [`ASKPASS_ENV`]. Answers only a password
/// prompt (never a yes/no question) with what the socket gives, once.
pub fn askpass(socket: &Path, prompt: &str) -> i32 {
    // ssh marks yes/no confirmations and notices; those never get the password.
    let kind = std::env::var("SSH_ASKPASS_PROMPT").unwrap_or_default();
    if matches!(kind.as_str(), "confirm" | "none") || !prompt.to_lowercase().contains("password") {
        return 1;
    }
    let Ok(mut conn) = std::os::unix::net::UnixStream::connect(socket) else {
        return 1;
    };
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let mut secret = String::new();
    if conn.read_to_string(&mut secret).is_err() || secret.is_empty() {
        wipe(&mut secret);
        return 1;
    }
    let mut out = std::io::stdout().lock();
    let ok = out.write_all(secret.as_bytes()).is_ok() && out.write_all(b"\n").is_ok();
    let _ = out.flush();
    wipe(&mut secret);
    if ok {
        0
    } else {
        1
    }
}

const INSTALL: &str = r#"umask 077
mkdir -p "$HOME/.ssh" && chmod 700 "$HOME/.ssh" && touch "$HOME/.ssh/authorized_keys" && chmod 600 "$HOME/.ssh/authorized_keys" || exit 3
f="$HOME/.ssh/authorized_keys"
grep -qF "$1" "$f" && exit 0
if [ -s "$f" ] && [ -n "$(tail -c 1 "$f")" ]; then printf '\n' >> "$f"; fi
printf '%s\n' "$2" >> "$f"
"#;

/// `POST /api/machines/install-key`: puts OpenDeck's public key in the remote
/// `authorized_keys` with the password, once, then checks again with the key.
/// Takes the password and wipes it.
pub fn install_key(ssh: &str, mut password: String, home: &Path) -> (u16, Value) {
    let answer = install(ssh, &password, home);
    wipe(&mut password);
    answer
}

fn install(ssh: &str, password: &str, home: &Path) -> (u16, Value) {
    if !valid_address(ssh) {
        return (200, failure(Reason::Address, ""));
    }
    if password.is_empty() || password.contains(['\n', '\r', '\0']) {
        return (400, json!({"error": "password"}));
    }
    let deadline = Instant::now() + Duration::from_secs(LIMIT);
    if let Some((count, at)) = WRONG.lock().unwrap().get(ssh).copied() {
        let since = at.elapsed();
        if count >= WRONG_LIMIT && since < LOCK {
            let wait = LOCK.saturating_sub(since).as_secs() + 1;
            return (
                200,
                json!({"ok": false, "step": "install", "reason": "locked", "retry_after": wait}),
            );
        }
    }
    let public = match public_key(home) {
        Ok(key) => key,
        Err(_) => return (500, json!({"error": "key_failed"})),
    };
    let blob = public
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let Ok(exe) = std::env::current_exe() else {
        return (500, json!({"error": "askpass_unavailable"}));
    };
    let Ok(server) = Askpass::start(password.to_owned()) else {
        return (500, json!({"error": "askpass_unavailable"}));
    };
    // ssh joins the remote words with spaces for the remote shell, so quote them.
    let (blob_arg, public_arg) = (shell_quote(&blob), shell_quote(&public));
    let mut cmd = Command::new("ssh");
    cmd.args([
        "-T",
        "-o",
        "BatchMode=no",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "PubkeyAuthentication=no",
        "-o",
        "PreferredAuthentications=keyboard-interactive,password",
        "-o",
        "NumberOfPasswordPrompts=1",
        "-o",
        "ConnectTimeout=5",
        "--",
        ssh,
        "/bin/sh",
        "-s",
        "--",
        &blob_arg,
        &public_arg,
    ])
    .env("SSH_ASKPASS", exe)
    .env("SSH_ASKPASS_REQUIRE", "force")
    .env(ASKPASS_ENV, server.socket())
    .env(
        "DISPLAY",
        std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into()),
    );
    let result = run(&mut cmd, INSTALL, LIMIT);
    let asked = server.asked.load(Ordering::SeqCst);
    drop(server);
    let out = match result {
        Ok(out) => out,
        Err(err) => return (200, failure(Reason::Timeout, &err.to_string())),
    };
    if out.status.success() {
        WRONG.lock().unwrap().remove(ssh);
        MODE.lock().unwrap().remove(ssh);
        // Proven only by a new login with OpenDeck's key; another key that works does not count.
        let key = home.join(KEY);
        let mut verified = check_by(ssh, false, Some(&key), deadline);
        verified["installed"] = json!(true);
        return (200, verified);
    }
    match ssh_error(&out) {
        Some(Reason::KeyNeeded) if asked => {
            let mut wrong = WRONG.lock().unwrap();
            let entry = wrong.entry(ssh.into()).or_insert((0, Instant::now()));
            if entry.1.elapsed() >= LOCK {
                entry.0 = 0;
            }
            entry.0 += 1;
            entry.1 = Instant::now();
            let left = WRONG_LIMIT.saturating_sub(entry.0);
            (
                200,
                json!({"ok": false, "step": "install", "reason": "wrong_password", "left": left}),
            )
        }
        Some(Reason::KeyNeeded) => (
            200,
            json!({"ok": false, "step": "install", "reason": "password_disabled", "public_key": public}),
        ),
        Some(reason) => (200, failure(reason, &last_line(&out.stderr))),
        None => (200, failure(Reason::Failed, &last_line(&out.stderr))),
    }
}

/// One check or key install at a time.
pub static BUSY: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_errors_are_named_from_their_output() {
        for (stderr, reason) in [
            ("ssh: Could not resolve hostname nope: nodename nor servname provided", Reason::Unreachable),
            ("ssh: connect to host 100.1.2.3 port 22: Operation timed out", Reason::Unreachable),
            ("ssh: connect to host 100.1.2.3 port 22: No route to host", Reason::Unreachable),
            ("ssh: connect to host 100.106.77.73 port 22: Connection refused", Reason::Refused),
            ("No ED25519 host key is known for mac and you have requested strict checking.\r\nHost key verification failed.", Reason::HostUnknown),
            ("@@@@@@@\n@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @\n@@@@@@@\nHost key verification failed.", Reason::HostChanged),
            ("june@mac: Permission denied (publickey,password,keyboard-interactive).", Reason::KeyNeeded),
            ("kex_exchange_identification: read: Connection reset by peer", Reason::Failed),
        ] {
            assert_eq!(classify(stderr), reason, "{stderr}");
        }
    }

    #[test]
    fn addresses_with_spaces_quotes_or_a_leading_dash_are_refused() {
        for ok in ["june@100.106.77.73", "studio", "me@host.local"] {
            assert!(valid_address(ok), "{ok}");
        }
        for bad in [
            "",
            " ",
            "a b",
            "-oProxyCommand=x",
            "a'b",
            "a\"b",
            "a\nb",
            "a`b`",
            "a\\b",
        ] {
            assert!(!valid_address(bad), "{bad:?}");
        }
    }

    #[test]
    fn every_deck_reason_has_english() {
        use crate::deck::{tile, Tiles, Wide, RED};
        for reason in [
            Reason::Address,
            Reason::Unreachable,
            Reason::Timeout,
            Reason::Refused,
            Reason::HostUnknown,
            Reason::HostChanged,
            Reason::KeyNeeded,
            Reason::NotMac,
            Reason::Unreadable,
            Reason::Failed,
        ] {
            let mut tiles = Tiles::from([(0, tile("Studio", "OFF", reason.short(), RED))]);
            crate::locale::render(&mut tiles, &mut Wide::default(), true);
            let sub = &tiles[&0].sub;
            assert!(
                !sub.chars().any(|c| ('가'..='힣').contains(&c)),
                "{reason:?}: {sub}"
            );
        }
    }

    #[test]
    fn wiping_zeroes_and_empties() {
        let mut s = String::from("hunter2");
        wipe(&mut s);
        assert!(s.is_empty());
    }

    #[test]
    fn askpass_answers_only_password_prompts() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("none");
        assert_eq!(
            askpass(
                &missing,
                "Are you sure you want to continue connecting (yes/no)?"
            ),
            1
        );
        assert_eq!(
            askpass(&missing, "(june@mac) Password:"),
            1,
            "no socket, no answer"
        );
    }

    #[test]
    fn the_askpass_socket_serves_once_and_disappears() {
        let server = Askpass::start("s3cret".into()).unwrap();
        let socket = server.socket();
        let dir = socket.parent().unwrap().to_owned();
        assert_eq!(
            std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let mut conn = std::os::unix::net::UnixStream::connect(&socket).unwrap();
        let mut got = String::new();
        conn.read_to_string(&mut got).unwrap();
        assert_eq!(got, "s3cret");
        assert!(server.asked.load(Ordering::SeqCst));
        // A second reader gets nothing.
        let second = std::os::unix::net::UnixStream::connect(&socket);
        if let Ok(mut second) = second {
            second
                .set_read_timeout(Some(Duration::from_millis(200)))
                .unwrap();
            let mut more = String::new();
            let _ = second.read_to_string(&mut more);
            assert!(more.is_empty());
        }
        drop(server);
        assert!(!dir.exists());
    }
}
