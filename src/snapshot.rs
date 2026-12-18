//! `--snapshot`: 기기 없이 한 화면을 그려 JSON으로 출력한다.

use crate::{
    app::Page,
    cli,
    features::usage,
    integrations::{machines, market},
    presentation,
    presentation::keys::screen_keys,
    util, App,
};
use anyhow::Result;
use serde_json::{json, Value};
use std::path::Path;

pub fn run(app: App, args: cli::Snapshot, home: &Path) -> Result<()> {
    let fixture = args
        .fixture
        .map(|p| -> Result<Value> { Ok(serde_json::from_slice(&std::fs::read(p)?)?) })
        .transpose()?;
    render(app, args.page, args.view, fixture, home)
}

fn render(
    mut app: App,
    page: Page,
    view: usize,
    fixture: Option<Value>,
    home: &Path,
) -> Result<()> {
    app.preview(page, view);
    let now = fixture
        .as_ref()
        .and_then(|v| v["now"].as_i64())
        .unwrap_or_else(util::now);
    match page {
        Page::Summary | Page::Limits => {
            app.data.usage_updated_at = Some(now);
            app.data.llms = fixture
                .as_ref()
                .map(usage::fixtures)
                .unwrap_or_else(|| usage::UsageService::default().collect(home, &app.cfg));
        }
        Page::Machines | Page::MachineDetail => {
            let detail = (page == Page::MachineDetail).then_some(0);
            app.data.machines = machines::collect(&app.cfg, home, detail)
        }
        Page::Stocks => {
            app.data.market[view] = if let Some(v) = fixture {
                app.cfg["market"]["enabled"] = json!(true);
                serde_json::from_value(v)?
            } else {
                let collector = market::Market::default();
                collector.set_enabled(app.cfg["market"]["enabled"] == true);
                collector.refresh(view, &app.cfg["market"])
            }
        }
        Page::Home => {}
    }
    let (tiles, wide) = presentation::render(&app, now);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"keys":screen_keys(&tiles),"wide":wide}))?
    );
    Ok(())
}
