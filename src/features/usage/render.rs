//! 요약·한도 비교·상세의 타일과 넓은 화면. 서비스 열 배치는 입력과 같은 규칙을 쓴다.

use super::calculation::{forecast, next_reset, pace, recommend, urgent, Forecast};
use super::model::{Llm, ProviderId};
use crate::deck::{blank, tile, Align, Tile, Tiles, Wide, BG, DIM, GREEN, RED, WHITE, YELLOW};
use chrono::{DateTime, Local};

/// 서비스 열 수. 위 칸과 아래 칸이 같은 서비스다.
pub const COLUMNS: usize = 5;

/// 위·아래 칸 번호가 가리키는 서비스 열
pub fn column(key: u8) -> usize {
    key as usize % COLUMNS
}

pub(super) fn until(reset: Option<i64>, now: i64) -> String {
    let Some(sec) = reset.map(|t| t - now) else {
        return "-".into();
    };
    if sec <= 0 {
        "리셋됨".into()
    } else if sec >= 86400 {
        format!("{}d{}h", sec / 86400, sec % 86400 / 3600)
    } else if sec >= 3600 {
        format!("{}h{:02}m", sec / 3600, sec % 3600 / 60)
    } else {
        format!("{}m", sec / 60)
    }
}

pub(super) fn percent(r: Option<f64>) -> String {
    r.map(|r| format!("{:.0}%", r * 100.))
        .unwrap_or_else(|| "-".into())
}

fn limit_color(r: Option<f64>) -> &'static str {
    match r {
        None => DIM,
        Some(r) if r > 0.4 => GREEN,
        Some(r) if r > 0.15 => YELLOW,
        _ => RED,
    }
}

impl Forecast {
    fn color(self) -> &'static str {
        match self {
            Self::Fast(_) => RED,
            Self::Waste(_) => YELLOW,
        }
    }
    fn message(self) -> String {
        match self {
            Self::Fast(h) if h < 48. => format!("{}시간 뒤 바닥", h.round_ties_even().max(1.)),
            Self::Fast(h) => format!("{:.0}일 뒤 바닥", h / 24.),
            Self::Waste(r) => format!("리셋 때 ~{:.0}% 남음", r * 100.),
        }
    }
    fn fill(self, t: &mut Tile) {
        t.bg = self.color().into();
        t.fg = BG;
        t.accent = BG;
    }
}

fn login(header: &str) -> Tile {
    let mut t = tile(header, "로그인", "길게: 로그인", YELLOW);
    t.border = Some(YELLOW);
    t
}

/// Keep the comparison grid in place while the wide display follows the selected service.
pub fn detail(llms: &[Llm], now: i64, id: ProviderId) -> (Tiles, Wide) {
    let mut tiles = grid(llms, now);
    let Some((col, model)) = llms
        .iter()
        .take(COLUMNS)
        .enumerate()
        .find(|(_, m)| m.id == id)
    else {
        // 선택한 서비스가 사라져도 상세에 머물며 정보 없음을 보인다.
        return (
            tiles,
            Wide::message(&id.label(), &["한도 정보 없음".into()]),
        );
    };
    let mut wide = Wide::default();
    wide.push(
        format!("{} · 한도", model.name),
        22,
        32,
        28.,
        model.color,
        Align::Left,
    );
    for (row, label) in ["5H", "주간"].into_iter().enumerate() {
        let tile = tiles.get_mut(&((col + COLUMNS * row) as u8)).unwrap();
        tile.border = Some(if tile.bg == BG { model.color } else { BG });
        let window = model.windows[row];
        let y = 90 + row as i32 * 58;
        let reset = match (model.login, window.remaining, window.reset) {
            (true, _, _) => "길게: 로그인".into(),
            (_, None, _) => "정보 없음".into(),
            (_, _, None) => "리셋 정보 없음".into(),
            (_, _, Some(at)) if at <= now => "리셋됨".into(),
            _ => format!("리셋 {}", until(window.reset, now)),
        };
        wide.push(label, 22, y, 23., DIM, Align::Left);
        wide.push(percent(window.remaining), 179, y, 32., WHITE, Align::Right);
        wide.push(reset, 434, y, 22., DIM, Align::Right);
    }
    (tiles, wide)
}

pub fn grid(llms: &[Llm], now: i64) -> Tiles {
    services(llms, now, true)
}

/// 서비스는 앞에서부터 열을 하나씩 차지한다.
fn services(llms: &[Llm], now: i64, grid: bool) -> Tiles {
    let mut p = blank();
    for (i, m) in llms.iter().take(COLUMNS).enumerate() {
        let i = i as u8;
        if grid {
            for (row, label) in ["5H", "주간"].into_iter().enumerate() {
                let header = format!("{} {label}", m.name);
                let l = m.windows[row];
                let warning = forecast(l, now, row == 1);
                let mut t = if m.login {
                    login(&header)
                } else if l.remaining.is_none() {
                    tile(header, "-", "없음", m.color)
                } else {
                    tile(
                        header,
                        percent(l.remaining),
                        warning
                            .map(Forecast::message)
                            .unwrap_or_else(|| format!("리셋 {}", until(l.reset, now))),
                        m.color,
                    )
                };
                if let Some(f) = warning {
                    f.fill(&mut t);
                    t.accent = m.color;
                }
                t.ratio = l.remaining;
                p.insert(i + row as u8 * COLUMNS as u8, t);
            }
            continue;
        }
        let b = m.binding();
        let warning = urgent(m, now);
        let mut t = tile(
            m.name,
            percent(b.and_then(|l| l.remaining)),
            b.map(|l| format!("리셋 {}", until(l.reset, now)))
                .unwrap_or_default(),
            m.color,
        );
        t.bars = ["5H", "주간"]
            .into_iter()
            .zip(m.windows)
            .map(|(label, l)| {
                (
                    label.into(),
                    l.remaining,
                    limit_color(l.remaining),
                    String::new(),
                )
            })
            .collect();
        if let Some(f) = warning {
            let c = f.color();
            t.accent = c;
            t.border = Some(c);
            t.bg = if c == RED { "#4a1d26" } else { "#4a3b14" }.into();
        } else if b.and_then(|l| l.remaining).is_some_and(|r| r < 0.15) {
            t.border = Some(RED);
        }
        p.insert(
            i,
            if m.login {
                tile(m.name, "로그인", "한도", YELLOW)
            } else {
                t
            },
        );
        let header = format!("{} 페이스", m.name);
        let week = m.windows[1];
        let t = if let Some(f) = forecast(week, now, true) {
            let mut t = tile(
                header,
                if matches!(f, Forecast::Fast(_)) {
                    "바닥 예상"
                } else {
                    "남음 예상"
                },
                f.message(),
                m.color,
            );
            f.fill(&mut t);
            t
        } else if let Some(v) = pace(week, now) {
            let (tag, c) = if v > 10. {
                ("과속", RED)
            } else if v < -10. {
                ("여유", GREEN)
            } else {
                ("적정", YELLOW)
            };
            tile(header, tag, format!("시간 대비 {v:+.0}%p"), c)
        } else {
            tile(header, "-", "정보 없음", m.color)
        };
        p.insert(i + COLUMNS as u8, t);
    }
    p
}

/// 4·5·10번에 서비스가 있어도 와이드에서는 같은 추천과 리셋 정보를 확인할 수 있다.
pub fn summary(
    llms: &[Llm],
    now: i64,
    updated_at: Option<i64>,
    show_info: bool,
) -> (Tiles, Option<Wide>) {
    let mut tiles = services(llms, now, false);
    let best = recommend(llms);
    let reset = next_reset(llms, now).map(|(name, t)| (name, until(Some(t), now)));
    let updated = updated_at
        .and_then(|at| DateTime::from_timestamp(at, 0))
        .map(|d| d.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_else(|| "-".into());
    if llms.len() < COLUMNS - 1 {
        if let Some((m, r)) = best {
            tiles.insert(
                3,
                tile(
                    "지금 쓰기 좋은",
                    m.name,
                    format!("여유 {}", percent(Some(r))),
                    m.color,
                ),
            );
        }
    }
    if llms.len() < COLUMNS {
        if let Some((name, left)) = &reset {
            tiles.insert(4, tile("다음 리셋", left, *name, DIM));
        }
        tiles.insert(9, tile("갱신", &updated, "30초마다", DIM));
    }

    let wide = show_info.then(|| {
        let mut wide = Wide::default();
        let best_text = best.map(|(m, r)| format!("{}  {}", m.name, percent(Some(r))));
        let reset_text = reset.map(|(name, left)| format!("{name}  {left}"));
        for (y, label, value, color) in [
            (
                42,
                "추천",
                best_text.as_deref().unwrap_or("-"),
                best.map_or(DIM, |(m, _)| m.color),
            ),
            (98, "다음 리셋", reset_text.as_deref().unwrap_or("-"), WHITE),
            (154, "갱신", updated.as_str(), WHITE),
        ] {
            wide.push(label, 22, y, 22., DIM, Align::Left);
            wide.push(value, 436, y, 27., color, Align::Right);
        }
        wide
    });
    (tiles, wide)
}
