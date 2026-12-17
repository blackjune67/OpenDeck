use anyhow::{bail, Result};
use serde_json::Value;
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
    time::Duration,
};
use wait_timeout::ChildExt;

pub fn read(path: impl AsRef<Path>) -> Value {
    std::fs::read(path)
        .ok()
        .and_then(|d| serde_json::from_slice(&d).ok())
        .unwrap_or_default()
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn number(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| text(v).replace(',', "").parse().ok())
        .filter(|n| n.is_finite())
}
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
/// RFC 3339 또는 `YYYY-MM-DD HH:MM:SS.f+09:00` 형식의 시각
pub fn iso(v: &Value) -> Option<chrono::DateTime<chrono::Utc>> {
    let s = v.as_str()?;
    chrono::DateTime::parse_from_rfc3339(s)
        .or_else(|_| chrono::DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f%:z"))
        .ok()
        .map(|d| d.to_utc())
}
/// 유닉스 초 숫자 또는 [`iso`] 문자열
pub fn timestamp(v: &Value) -> Option<i64> {
    v.as_f64()
        .map(|x| x as i64)
        .or_else(|| iso(v).map(|x| x.timestamp()))
}

pub fn shell_quote(v: &str) -> String {
    format!("'{}'", v.replace('\'', "'\"'\"'"))
}

pub fn run(cmd: &mut Command, input: &str, timeout: u64) -> Result<Output> {
    cmd.stdin(if input.is_empty() {
        Stdio::null()
    } else {
        Stdio::piped()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.as_bytes().to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
    }
    // Drain both pipes while waiting so large SSH responses cannot stall the child.
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let drain = |mut pipe: Box<dyn std::io::Read + Send>| {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            std::io::Read::read_to_end(&mut pipe, &mut out).map(|_| out)
        })
    };
    let out = drain(Box::new(stdout));
    let err = drain(Box::new(stderr));
    let Some(status) = child.wait_timeout(Duration::from_secs(timeout))? else {
        let _ = child.kill();
        let _ = child.wait();
        bail!("command timed out after {timeout}s");
    };
    Ok(Output {
        status,
        stdout: out.join().unwrap()?,
        stderr: err.join().unwrap()?,
    })
}

pub fn host(host: Option<&str>, script: &str, timeout: u64) -> Result<Output> {
    let mut command = match host {
        Some(host) => {
            let mut cmd = Command::new("ssh");
            cmd.args([
                "-T",
                "-o",
                "BatchMode=yes",
                "-o",
                "ConnectTimeout=5",
                "--",
                host,
                "/bin/bash",
                "-s",
            ]);
            cmd
        }
        None => Command::new("/bin/bash"),
    };
    run(
        &mut command,
        &format!(
            r#"export PATH="$HOME/.local/bin:/opt/homebrew/bin:$PATH"
{script}
"#
        ),
        timeout,
    )
}

pub fn output(out: Result<Output>) -> Option<String> {
    let out = out.ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

pub fn json(out: Result<Output>) -> Value {
    output(out)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn osa(script: &str) -> bool {
    output(run(Command::new("osascript").args(["-e", script]), "", 10)).is_some()
}
