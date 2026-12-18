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
        Page::Summary => {
            let (tiles, info) =
                usage::summary(&data.llms, now, data.usage_updated_at, nav.summary_info);
            (tiles, info.unwrap_or_else(clock))
        }
        Page::Limits => match nav.limit_focus {
            Some(id) => usage::detail(&data.llms, now, id),
            None => (usage::grid(&data.llms, now), clock()),
        },
        Page::Machines => (machines::render(&data.machines, &app.cfg), clock()),
        Page::Stocks => super::market::render(
            nav.view,
            &data.market[nav.view],
            &market::Settings::read(&app.cfg["market"]),
        ),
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
    let brightness = if nav.page.home_key_adjusts_brightness() {
        format!("길게: 밝기 {}", LEVELS[app.bright_idx()])
    } else {
        String::new()
    };
    let (left, center, right) = match nav.page {
        Page::Home => {
            let count = util::list(app.layout_pages()).len().max(1);
            let header = format!("{}/{}", nav.layout_page + 1, count);
            (
                tile("이전", "◀", "", DIM),
                tile(header, "홈", &brightness, DIM),
                tile("다음", "▶", "", DIM),
            )
        }
        Page::Limits => (
            Default::default(),
            tile("한도", "홈", &brightness, DIM),
            Default::default(),
        ),
        Page::MachineDetail => (
            tile("뒤로", "◀", "머신", DIM),
            tile("기기", "홈", &brightness, DIM),
            tile("다음", "▶", "다음 기기", DIM),
        ),
        page @ (Page::Summary | Page::Machines | Page::Stocks) => {
            let (position, total) = page.feature_position().unwrap();
            let arrow = |direction, label, symbol| {
                let target = page.adjacent(direction);
                let name = HOME_ITEMS
                    .iter()
                    .find(|item| Some(item.1) == target)
                    .map_or("", |item| item.2);
                let mut key = tile(label, symbol, name, DIM);
                if target.is_none() {
                    key.fg = "#62677a";
                    key.accent = "#62677a";
                }
                key
            };
            (
                arrow(-1, "이전", "◀"),
                tile(format!("{position}/{total} 페이지"), "홈", &brightness, DIM),
                arrow(1, "다음", "▶"),
            )
        }
    };
    for (i, mut t) in [(10, left), (11, center), (12, right)] {
        if !t.title.is_empty() {
            t.bg = "#24283b".into();
        }
        tiles.insert(i, t);
    }
    (tiles, wide)
}
