//! 페이지별 기본 화면: 위 열 칸, 아래 세 칸, 넓은 화면

use crate::app::{App, Page, HOME_ITEMS};
use crate::deck::{blank, tile, Tiles, Wide, DIM};
use crate::features::market;
use crate::features::usage;
use crate::integrations::machines;
use crate::system::{apps, controls, controls::LEVELS};
use crate::util;

/// 키 할당을 덮기 전의 화면. 번역은 하지 않는다.
pub fn page(app: &App, wall: chrono::DateTime<chrono::Utc>) -> (Tiles, Wide) {
    let now = wall.timestamp();
    let nav = app.nav();
    let data = &app.data;
    let stocks = (nav.page == Page::Stocks).then(|| market::Settings::read(&app.cfg["market"]));
    let neighbors = stocks
        .as_ref()
        .and_then(|settings| settings.neighbors(nav.view));
    let paging = app.paging_enabled();
    let en = app.en();
    let clock = || super::clock::face(app, wall);
    let (mut tiles, mut wide) = match nav.page {
        Page::Home => {
            let mut p = blank();
            for (i, key) in app.shortcuts().iter().enumerate() {
                if key["type"] == "app" {
                    p.insert(i as u8, apps::tile(key, en));
                } else if let Some(name) = key["name"].as_str() {
                    let mut folder = tile("", name, "", "#7aa2f7");
                    folder.folder_color = Some(key["color"].as_str().unwrap_or("#7aa2f7").into());
                    folder.app_icon = key["icon"].as_str().map(str::to_owned);
                    p.insert(i as u8, folder);
                } else if let Some(media) = controls::media_tile(util::text(key), en) {
                    p.insert(i as u8, media);
                } else if let Some(nav) = controls::navigation(util::text(key), en) {
                    p.insert(i as u8, nav);
                } else if let Some(&(_, _, name, sub, color)) =
                    HOME_ITEMS.iter().find(|item| key == item.0)
                {
                    p.insert(i as u8, tile("", name, sub, color));
                } else if let Some(id) = key
                    .as_str()
                    .filter(|id| *id != "none" && controls::action(id, false).is_some())
                {
                    // 새 배치 형식의 동작 칸: 키 할당과 같은 그림
                    p.insert(i as u8, controls::action_tile(&app.cfg, id, en));
                }
            }
            (p, clock())
        }
        Page::Summary => (usage::render(&data.llms, now, false), clock()),
        Page::Limits => match nav.limit_focus {
            Some(id) => usage::detail(&data.llms, now, id),
            None => (usage::render(&data.llms, now, true), clock()),
        },
        Page::Machines => (machines::render(&data.machines, &app.cfg), clock()),
        Page::Stocks => {
            super::market::render(nav.view, &data.market[nav.view], stocks.as_ref().unwrap())
        }
        Page::MachineDetail => {
            let m = data.machines.get(nav.device_idx);
            (
                m.map_or_else(blank, |m| machines::detail(m, app.armed_cleanup())),
                Wide::message(
                    m.map_or("-", |m| m.name.as_str()),
                    &[if m.is_some_and(|m| m.mole) {
                        "아래 오른쪽: 길게 2번 = 실행 · 짧게 = 설명"
                    } else {
                        "Mole 이 설치되지 않은 기기"
                    }
                    .into()],
                ),
            )
        }
    };
    if let Some((title, lines)) = app.toast() {
        wide = Wide::message(title, lines);
    }
    let brightness = format!("길게: 밝기 {}", LEVELS[app.bright_idx()]);
    let total = if app.cfg["parcels"]["enabled"] == true {
        8
    } else {
        7
    };
    let (left, center, right) = match nav.page {
        Page::Limits if nav.limit_focus.is_some() => (
            ("뒤로", "◀", "요약"),
            tile("한도", "홈", &brightness, DIM),
            ("다음", "▶", ""),
        ),
        // 짧게 누르면 다른 기능 화면처럼 홈으로 간다(app/input.rs press).
        Page::MachineDetail => (
            ("뒤로", "◀", "머신"),
            tile("기기", "홈", &brightness, DIM),
            ("다음", "▶", "다음 기기"),
        ),
        page => {
            let header = if page == Page::Home && app.layout_pages().is_array() {
                format!(
                    "{}/{}",
                    nav.layout_page + 1,
                    util::list(app.layout_pages()).len()
                )
            } else {
                format!("{}/{total} 페이지", page.id())
            };
            let middle = if let Some(settings) = stocks {
                let hint = if !settings.enabled {
                    "증시 꺼짐".to_owned()
                } else {
                    neighbors.map_or_else(
                        || market::VIEWS[nav.view].label().to_owned(),
                        |(_, id)| format!("→ {}", market::VIEWS[id].label()),
                    )
                };
                tile(header, "보기", hint, DIM)
            } else {
                tile(header, "홈", &brightness, DIM)
            };
            if let Some((previous, next)) = neighbors.filter(|_| !paging) {
                (
                    ("이전 보기", "◀", market::VIEWS[previous].label()),
                    middle,
                    ("다음 보기", "▶", market::VIEWS[next].label()),
                )
            } else if page == Page::Stocks && paging {
                let destination = |direction| {
                    let target = page.step(direction);
                    HOME_ITEMS
                        .iter()
                        .find(|item| item.1 == target)
                        .map_or("", |item| item.2)
                };
                (
                    ("이전", "◀", destination(-1)),
                    middle,
                    ("다음", "▶", destination(1)),
                )
            } else {
                (("이전", "◀", ""), middle, ("다음", "▶", ""))
            }
        }
    };
    for (i, mut t) in [
        (10, tile(left.0, left.1, left.2, DIM)),
        (11, center),
        (12, tile(right.0, right.1, right.2, DIM)),
    ] {
        let local_key = i == 11 || neighbors.is_some() || (i == 10 && app.needs_summary_back_key());
        if !paging && !local_key {
            t = Default::default();
        } else {
            t.bg = "#24283b".into();
        }
        tiles.insert(i, t);
    }
    (tiles, wide)
}
