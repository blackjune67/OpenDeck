//! 명령행 인자 해석. 인자를 앞에서부터 한 번만 훑어 오류 우선순위를 유지한다.

use crate::app::Page;
use crate::integrations::market;
use anyhow::{bail, Context, Result};
use std::{ffi::OsString, path::PathBuf};

pub const HELP: &str =
    "agentdeck [--config PATH] [--snapshot PAGE [--view VIEW] [--fixture PATH]]\n\
                        agentdeck --claude-statusline";

/// 스냅샷 한 장을 만드는 데 필요한 인자
pub struct Snapshot {
    pub config: PathBuf,
    pub page: Page,
    pub view: usize,
    pub fixture: Option<PathBuf>,
}

pub enum Mode {
    Help,
    /// Claude Code status line. `pass`이면 이전 명령에 입력을 전달한다.
    ClaudeStatusline {
        pass: bool,
    },
    Run {
        config: PathBuf,
    },
    Snapshot(Snapshot),
}

pub fn parse(args: Vec<OsString>) -> Result<Mode> {
    // status line은 단독 인자일 때만 설정·웹 서버·기기보다 먼저 실행한다.
    if args.len() == 1
        && (args[0] == "--claude-statusline" || args[0] == "--claude-statusline-pass")
    {
        return Ok(Mode::ClaudeStatusline {
            pass: args[0] == "--claude-statusline-pass",
        });
    }
    let mut args = args.iter();
    let mut config = PathBuf::from("config.json");
    let mut page = None;
    let mut view = None;
    let mut fixture = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") => return Ok(Mode::Help),
            Some("--config") => {
                config = PathBuf::from(args.next().context("--config requires a path")?)
            }
            Some("--snapshot") => {
                page = Some(
                    args.next()
                        .and_then(|p| p.to_str())
                        .and_then(|p| p.parse::<u8>().ok())
                        .and_then(|p| Page::try_from(p).ok())
                        .context("invalid snapshot page")?,
                )
            }
            Some("--view") => {
                view = Some(
                    args.next()
                        .and_then(|v| v.to_str())
                        .and_then(|v| market::VIEWS.iter().position(|s| *s == v))
                        .context("invalid market view")?,
                )
            }
            Some("--fixture") => {
                fixture = Some(PathBuf::from(
                    args.next().context("--fixture requires a path")?,
                ))
            }
            _ => bail!("unknown argument {}", arg.to_string_lossy()),
        }
    }
    if view.is_some() && page != Some(Page::Stocks) {
        bail!("--view requires --snapshot 6");
    }
    if fixture.is_some() && !matches!(page, Some(Page::Summary | Page::Limits | Page::Stocks)) {
        bail!("--fixture requires snapshot page 1, 2, or 6");
    }
    Ok(match page {
        Some(page) => Mode::Snapshot(Snapshot {
            config,
            page,
            view: view.unwrap_or_default(),
            fixture,
        }),
        None => Mode::Run { config },
    })
}
