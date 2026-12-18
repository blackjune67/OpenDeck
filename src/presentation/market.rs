use crate::{
    deck::{blank, tile, Align, Tiles, Wide, BG, DIM, RED},
    features::market::{slots, MarketView, Settings, Snapshot, VIEWS},
};
fn signed(v: Option<f64>) -> String {
    v.map(|v| format!("{v:+.2}%")).unwrap_or_else(|| "-".into())
}
fn heat(change: Option<f64>, scale: f64) -> String {
    let Some(change) = change else {
        return BG.into();
    };
    let tint = if change >= 0. {
        [229, 72, 77]
    } else {
        [59, 111, 245]
    };
    let t = if change.abs() >= 0.02 {
        0.25 + 0.75 * (change.abs() / scale).min(1.)
    } else {
        0.
    };
    let [r, g, b] = [31, 34, 51].map(|x| x as f64);
    let rgb = [r, g, b]
        .into_iter()
        .zip(tint)
        .map(|(b, c)| format!("{:02x}", (b + (f64::from(c) - b) * t) as u8))
        .collect::<String>();
    format!("#{rgb}")
}
pub fn render(view: usize, s: &Snapshot, settings: &Settings) -> (Tiles, Wide) {
    let mut tiles = blank();
    if !settings.enabled {
        tiles.insert(0, tile("주식", "증시 꺼짐", "설정에서 증시 켜기", DIM));
        return (tiles, Wide::message("주식", &["설정에서 증시 켜기".into()]));
    }
    match s.quotes.as_deref() {
        None => {
            tiles.insert(
                0,
                tile(
                    VIEWS[view].label(),
                    "-",
                    if s.failed {
                        "연결 안 됨"
                    } else {
                        "불러오는 중"
                    },
                    if s.failed { RED } else { DIM },
                ),
            );
        }
        Some([]) => {
            tiles.insert(
                0,
                tile(
                    VIEWS[view].label(),
                    "-",
                    match VIEWS[view] {
                        MarketView::Portfolio => "설정에서 종목 추가",
                        MarketView::Sectors => "설정에서 업종 선택",
                        _ => "데이터 없음",
                    },
                    DIM,
                ),
            );
        }
        Some(quotes) => {
            for (i, q) in slots(view, quotes, settings.movers_count) {
                let mut t = if let Some(value) = &q.value {
                    tile(&q.name, value, q.note.as_deref().unwrap_or(""), DIM)
                } else {
                    tile(&q.name, signed(q.change), &q.price, DIM)
                };
                t.raw_header = true;
                t.header_fg = Some(crate::deck::WHITE);
                t.bg = heat(q.change, if q.value.is_some() { 1.5 } else { 6. });
                tiles.insert(i as u8, t);
            }
        }
    }
    let mut wide = Wide::default();
    for (i, ix) in s.indices.iter().take(2).enumerate() {
        let x = 24 + i as i32 * 220;
        wide.push(&ix.name, x, 30, 22., "#a9b1d6", Align::Left);
        wide.push(&ix.price, x, 74, 40., "#e6e9f5", Align::Left);
        wide.push(
            signed(ix.change),
            x,
            114,
            28.,
            if ix.change.unwrap_or(0.) >= 0. {
                "#e5484d"
            } else {
                "#3b6ff5"
            },
            Align::Left,
        );
    }
    if let Some((position, total)) = settings.position(view) {
        wide.push(
            format!("{position}/{total}"),
            436,
            30,
            20.,
            DIM,
            Align::Right,
        );
    }
    wide.push(
        format!("▲ {}", s.breadth.0),
        24,
        160,
        22.,
        "#e5484d",
        Align::Left,
    );
    wide.push(
        format!("▼ {}", s.breadth.1),
        120,
        160,
        22.,
        "#3b6ff5",
        Align::Left,
    );
    let status = if s.indices.is_empty() || s.indices.iter().all(|i| i.status.is_empty()) {
        "-"
    } else if s.indices.iter().any(|i| i.status == "OPEN") {
        "장중"
    } else {
        "장 마감"
    };
    wide.push(
        format!("{} · {status}", VIEWS[view].label()),
        436,
        160,
        20.,
        DIM,
        Align::Right,
    );
    (tiles, wide)
}
