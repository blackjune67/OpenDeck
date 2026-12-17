//! 페이지별 기본 화면: 위 열 칸, 아래 세 칸, 넓은 화면

use crate::app::{App, Page, HOME_ITEMS};
use crate::deck::{blank, tile, Align, Tiles, Wide, DIM};
use crate::features::usage;
use crate::integrations::{agents, machines, market, worktrees};
use crate::system::{apps, controls, controls::LEVELS};
use crate::util;

/// 키 할당을 덮기 전의 화면. 번역은 하지 않는다.
pub fn page(app: &App, now: i64, blink: bool) -> (Tiles, Wide) {
    let nav = app.nav();
    let data = &app.data;
    let en = app.en();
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
                } else if let Some(label) = controls::media_label(util::text(key), en) {
                    p.insert(i as u8, tile("MEDIA", label, "", "#7aa2f7"));
                } else if let Some(nav) = controls::navigation(util::text(key), en) {
                    p.insert(i as u8, nav);
                } else if let Some(&(_, _, name, sub, color)) =
                    HOME_ITEMS.iter().find(|item| key == item.0)
                {
                    p.insert(i as u8, tile("", name, sub, color));
                }
            }
            (p, clock(now))
        }
        Page::Summary => {
            let p = usage::render(&data.llms, now, false);
            let mut wide = clock(now);
            if !data.llms.is_empty() {
                wide.push("서비스를 눌러 한도 보기", 229, 21, 21., DIM, Align::Center);
            }
            (p, wide)
        }
        Page::Limits => match nav.limit_focus {
            Some(id) => usage::detail(&data.llms, now, id),
            None => (usage::render(&data.llms, now, true), clock(now)),
        },
        Page::Agents => (
            agents::render(&data.groups, &app.acked(), blink),
            worktrees::summary(data.worktrees.as_deref()),
        ),
        Page::Machines => (machines::render(&data.machines, &app.cfg), clock(now)),
        Page::Stocks => market::render(nav.view, &data.market[nav.view]),
        Page::Worktrees => (
            worktrees::render(data.worktrees.as_deref(), app.armed_worktree()),
            Wide::message(
                "워크트리",
                &[
                    "누르기 2번: 정리 가능 → 삭제".into(),
                    "누르기 2번: 그 외 → 총괄에 정리 요청".into(),
                    "길게: Herdr 에서 열기".into(),
                ],
            ),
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
    let brightness = format!("길게: 밝기 {}", LEVELS[app.bright_idx()]);
    let total = if app.cfg["parcels"]["enabled"] == true {
        9
    } else {
        8
    };
    let (left, center, right) = match nav.page {
        Page::Limits if nav.limit_focus.is_some() => (
            ("뒤로", "◀", "요약"),
            tile("한도", "홈", &brightness, DIM),
            ("다음", "▶", ""),
        ),
        Page::Worktrees => (
            ("뒤로", "◀", "작업 현황"),
            tile("워크트리", "갱신", &brightness, DIM),
            ("다음", "▶", "머신"),
        ),
        Page::MachineDetail => (
            ("뒤로", "◀", "머신"),
            tile("기기", "갱신", &brightness, DIM),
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
            let middle = if page == Page::Stocks {
                tile(
                    header,
                    "보기",
                    format!("→ {}", market::LABELS[(nav.view + 1) % 6]),
                    DIM,
                )
            } else {
                tile(header, "홈", &brightness, DIM)
            };
            (("이전", "◀", ""), middle, ("다음", "▶", ""))
        }
    };
    for (i, mut t) in [
        (10, tile(left.0, left.1, left.2, DIM)),
        (11, center),
        (12, tile(right.0, right.1, right.2, DIM)),
    ] {
        t.bg = "#24283b".into();
        tiles.insert(i, t);
    }
    (tiles, wide)
}

pub fn clock(now: i64) -> Wide {
    let t = chrono::DateTime::from_timestamp(now, 0)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    let mut w = Wide::default();
    w.push(
        t.format("%H:%M").to_string(),
        229,
        87,
        84.,
        "#e6e9f5",
        Align::Center,
    );
    w.push(
        t.format("%m월 %d일").to_string(),
        229,
        156,
        23.,
        DIM,
        Align::Center,
    );
    w
}
