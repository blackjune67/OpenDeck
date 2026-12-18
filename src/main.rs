//! OpenDeck 진입점: 모듈 선언, 초기 조립, 실행 모드 선택, 최상위 오류 처리

mod app;
mod cli;
mod config;
mod dashboard;
mod deck;
mod features;
mod integrations;
mod locale;
mod presentation;
mod runtime;
mod snapshot;
mod system;
mod util;

// 다른 모듈이 `crate::controls`처럼 짧은 경로로 쓴다.
use integrations::claude_statusline;
use system::{apps, controls};

use anyhow::{Context, Result};
use app::App;
use config::load_config;
use std::path::PathBuf;

fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("HOME").context("HOME is unavailable")?,
    ))
}

fn main_result() -> Result<()> {
    match cli::parse(std::env::args_os().skip(1).collect())? {
        cli::Mode::Help => {
            println!("{}", cli::HELP);
            Ok(())
        }
        cli::Mode::ClaudeStatusline { pass } => claude_statusline::run(home()?, pass),
        cli::Mode::Snapshot(args) => {
            let home = home()?;
            let app = App::new(load_config(&args.config)?);
            snapshot::run(app, args, &home)
        }
        cli::Mode::Run { config } => {
            let home = home()?;
            integrations::ssh::sweep_askpass();
            // agentdeck → opendeck 이름 변경: 같은 폴더면 Claude Code 상태줄 연동을 새 경로로 옮긴다.
            match claude_statusline::connection::follow_rename() {
                Ok(true) => eprintln!("Claude Code status line now runs opendeck"),
                Ok(false) => {}
                Err(e) => eprintln!("warning: Claude Code status line left as is: {e:#}"),
            }
            let app = App::new(load_config(&config)?);
            runtime::run(app, home, config)
        }
    }
}
fn main() {
    // ssh's password helper for a one-time key install (see integrations::ssh).
    if let Some(socket) = std::env::var_os(integrations::ssh::ASKPASS_ENV) {
        let prompt = std::env::args().nth(1).unwrap_or_default();
        std::process::exit(integrations::ssh::askpass(
            std::path::Path::new(&socket),
            &prompt,
        ));
    }
    if let Err(err) = main_result() {
        eprintln!(
            "{}",
            format!("{err:#}")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        );
        std::process::exit(2);
    }
}

#[cfg(test)]
mod hardware_tests;
