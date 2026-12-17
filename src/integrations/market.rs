//! Market data collection and rendering models.

use crate::{
    deck::{blank, tile, Align, Tiles, Wide, BG, DIM, RED},
    util::{list, number, osa, text},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, Instant};

pub const VIEWS: [&str; 6] = ["top", "kosdaq", "movers", "portfolio", "sectors", "macro"];
pub const LABELS: [&str; 6] = [
    "코스피 상위",
    "코스닥 상위",
    "업종 등락",
    "내 포트폴리오",
    "관심 업종",
    "환율·원자재·금리",
];
const SECTORS: [&str; 10] = [
    "반도체와반도체장비",
    "전기제품",
    "자동차",
    "조선",
    "우주항공과국방",
    "생물공학",
    "제약",
    "은행",
    "증권",
    "소프트웨어",
];
const MACRO: [(&str, &str, &str, &str); 10] = [
    ("USD/KRW", "exchange", "FX_USDKRW", "fx"),
    ("100JPY/KRW", "exchange", "FX_JPYKRW", "fx"),
    ("EUR/KRW", "exchange", "FX_EURKRW", "fx"),
    ("DXY", "exchange", ".DXY", "num"),
    ("WTI", "energy", "CLcv1", "usd"),
    ("Brent", "energy", "LCOcv1", "usd"),
    ("Gold", "metals", "GCcv1", "usd"),
    ("Silver", "metals", "SIcv1", "usd"),
    ("US 10Y", "bond", "US10YT=RR", "rate"),
    ("US 2Y", "bond", "US2YT=RR", "rate"),
];
const INDUSTRY: &str = "/api/stocks/industry?page=1&pageSize=100";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Quote {
    pub name: String,
    pub change: Option<f64>,
    pub price: String,
    pub code: String,
    pub value: Option<String>,
    pub note: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Index {
    pub name: String,
    pub price: String,
    pub change: Option<f64>,
    pub status: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub quotes: Option<Vec<Quote>>,
    pub indices: Vec<Index>,
    pub breadth: (i64, i64),
}
fn ratio(d: &Value, key: &str) -> Option<f64> {
    let v = number(&d[key])?;
    let code = number(&d["compareToPreviousPrice"]["code"])
        .or_else(|| number(&d["fluctuationsType"]["code"]));
    Some(if matches!(code, Some(4. | 5.)) && v > 0. {
        -v
    } else {
        v
    })
}
fn quote(d: &Value, code: &str) -> Quote {
    Quote {
        name: d["stockName"].as_str().unwrap_or(code).into(),
        change: ratio(d, "fluctuationsRatio"),
        price: text(&d["closePrice"]).into(),
        code: code.into(),
        ..Quote::default()
    }
}
fn group(d: &Value) -> Quote {
    Quote {
        name: text(&d["name"]).into(),
        change: ratio(d, "changeRate"),
        price: format!("▲{} ▼{}", count(&d["riseCount"]), count(&d["fallCount"])),
        code: d["no"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| d["no"].as_i64().map(|n| n.to_string()))
            .unwrap_or_default(),
        ..Quote::default()
    }
}
fn count(v: &Value) -> i64 {
    number(v).unwrap_or_default() as i64
}
fn signed(v: Option<f64>) -> String {
    v.map(|v| format!("{v:+.2}%")).unwrap_or_else(|| "-".into())
}
fn grouped(n: f64, decimals: usize) -> String {
    let s = format!("{n:.decimals$}");
    let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
    let whole = whole.strip_prefix('-').unwrap_or(whole);
    let mut out = if n.is_sign_negative() {
        "-".to_string()
    } else {
        String::new()
    };
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{out}.{frac}")
}
fn indicator(item: (&str, &str, &str, &str), get: &impl Fn(&str) -> Option<Value>) -> Quote {
    let (name, category, code, fmt) = item;
    let mut q = Quote {
        name: name.into(),
        code: code.into(),
        value: Some("-".into()),
        ..Quote::default()
    };
    let Some(result) = get(&format!(
        "/front-api/marketIndex/productDetail?category={category}&reutersCode={code}"
    ))
    .and_then(|v| v.get("result").cloned()) else {
        q.note = Some("조회 실패".into());
        return q;
    };
    q.change = ratio(&result, "fluctuationsRatio");
    let Some(price) = number(&result["closePrice"]) else {
        q.note = Some(String::new());
        return q;
    };
    let (value, note) = match fmt {
        "rate" => {
            let mut diff = number(&result["fluctuations"]).unwrap_or_default();
            if q.change.is_some_and(|r| r < 0.) && diff > 0. {
                diff = -diff;
            }
            (format!("{price:.3}%"), format!("{:+.1}bp", diff * 100.))
        }
        "fx" => (grouped(price, 1), signed(q.change)),
        "usd" => (format!("${}", grouped(price, 2)), signed(q.change)),
        _ => (grouped(price, 2), signed(q.change)),
    };
    q.value = Some(value);
    q.note = Some(note);
    q
}
fn quotes(
    view: usize,
    cfg: &Value,
    get: &(impl Fn(&str) -> Option<Value> + Sync),
) -> Option<Vec<Quote>> {
    Some(match view {
        0 | 1 => {
            let name = ["KOSPI", "KOSDAQ"][view];
            list(
                &get(&format!(
                    "/api/stocks/marketValue/{name}?page=1&pageSize=16"
                ))?["stocks"],
            )
            .iter()
            .filter(|r| r["stockEndType"] == "stock")
            .take(10)
            .map(|r| quote(r, text(&r["itemCode"])))
            .collect()
        }
        2 => {
            let mut rows: Vec<_> = list(&get(INDUSTRY)?["groups"])
                .iter()
                .map(group)
                .filter(|q| q.change.is_some())
                .collect();
            rows.sort_by(|a, b| b.change.unwrap().total_cmp(&a.change.unwrap()));
            if rows.len() >= 10 {
                rows.drain(5..rows.len() - 5);
            }
            rows
        }
        3 => list(&cfg["portfolio"])
            .iter()
            .filter_map(Value::as_str)
            .take(10)
            .map(|code| {
                get(&format!("/api/stock/{code}/basic"))
                    .map(|d| quote(&d, code))
                    .unwrap_or_else(|| Quote {
                        name: code.into(),
                        code: code.into(),
                        price: "조회 실패".into(),
                        ..Quote::default()
                    })
            })
            .collect(),
        4 => {
            let names: Vec<_> = cfg
                .get("sectors")
                .map(|s| list(s).iter().filter_map(Value::as_str).collect())
                .unwrap_or_else(|| SECTORS.to_vec());
            let rows: Vec<_> = list(&get(INDUSTRY)?["groups"]).iter().map(group).collect();
            names
                .into_iter()
                .take(10)
                .map(|name| {
                    rows.iter()
                        .rev()
                        .find(|q| q.name == name)
                        .cloned()
                        .unwrap_or_else(|| Quote {
                            name: name.into(),
                            price: "없는 업종".into(),
                            ..Quote::default()
                        })
                })
                .collect()
        }
        5 => std::thread::scope(|s| {
            MACRO
                .chunks(5)
                .flat_map(|chunk| {
                    let tasks: Vec<_> = chunk
                        .iter()
                        .map(|&item| s.spawn(move || indicator(item, get)))
                        .collect();
                    tasks
                        .into_iter()
                        .map(|task| task.join().unwrap())
                        .collect::<Vec<_>>()
                })
                .collect()
        }),
        _ => return None,
    })
}

#[derive(Default)]
pub struct Market {
    cache: [Option<(Instant, Vec<Quote>)>; 6],
}
impl Market {
    pub fn refresh(&mut self, view: usize, cfg: &Value) -> Snapshot {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(10))
            .build();
        self.fetch(view, cfg, &|path| {
            agent
                .get(&format!("https://m.stock.naver.com{path}"))
                .set("User-Agent", "Mozilla/5.0")
                .call()
                .ok()?
                .into_json()
                .ok()
        })
    }
    fn fetch(
        &mut self,
        view: usize,
        cfg: &Value,
        get: &(impl Fn(&str) -> Option<Value> + Sync),
    ) -> Snapshot {
        if cfg["enabled"] != true {
            return Snapshot::default();
        }
        let cached = &mut self.cache[view];
        let (indices, breadth) = std::thread::scope(|s| {
            let wide = s.spawn(|| {
                let indices = ["KOSPI", "KOSDAQ"]
                    .iter()
                    .map(|name| {
                        let d = get(&format!("/api/index/{name}/basic")).unwrap_or_default();
                        Index {
                            name: (*name).into(),
                            price: d["closePrice"].as_str().unwrap_or("-").into(),
                            change: ratio(&d, "fluctuationsRatio"),
                            status: text(&d["marketStatus"]).into(),
                        }
                    })
                    .collect();
                let groups = get(INDUSTRY).unwrap_or_default();
                let breadth = list(&groups["groups"]).iter().fold((0, 0), |(r, f), g| {
                    (r + count(&g["riseCount"]), f + count(&g["fallCount"]))
                });
                (indices, breadth)
            });
            if cached
                .as_ref()
                .is_none_or(|(t, _)| t.elapsed() >= Duration::from_secs(60))
            {
                if let Some(q) = quotes(view, cfg, get) {
                    *cached = Some((Instant::now(), q));
                }
            }
            wide.join().unwrap()
        });
        Snapshot {
            quotes: cached.as_ref().map(|(_, q)| q.clone()),
            indices,
            breadth,
        }
    }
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
pub fn render(view: usize, s: &Snapshot) -> (Tiles, Wide) {
    let mut tiles = blank();
    match s.quotes.as_deref() {
        None => {
            tiles.insert(0, tile("히트맵", "-", "연결 안 됨", RED));
        }
        Some([]) => {
            tiles.insert(0, tile(LABELS[view], "-", "config 에 종목 추가", DIM));
        }
        Some(quotes) => {
            for (i, q) in quotes.iter().take(10).enumerate() {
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
    let status = if s.indices.iter().any(|i| i.status == "OPEN") {
        "장중"
    } else {
        "장 마감"
    };
    wide.push(
        format!("{} · {status}", LABELS[view]),
        436,
        160,
        20.,
        DIM,
        Align::Right,
    );
    (tiles, wide)
}
pub fn open_heattab() {
    osa(r#"tell application "Google Chrome"
  activate
  if (count of windows) = 0 then make new window
  tell front window to make new tab at end of tabs
end tell"#);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn naver(path: &str) -> Option<Value> {
        if path.starts_with("/api/index/") {
            return Some(
                json!({"closePrice":"2,345.60","fluctuationsRatio":"0.42", "marketStatus":"OPEN"}),
            );
        }
        if path.starts_with("/api/stocks/marketValue/") {
            return Some(json!({"stocks":[
                {"stockEndType":"fund","stockName":"Fund"},
                {"stockEndType":"stock","stockName":if path.contains("KOSDAQ") {"Q"} else {"P"},
                 "itemCode":"123","closePrice":"10,000","fluctuationsRatio":"1.20","compareToPreviousPrice":{"code":"5"}}
            ]}));
        }
        if path == INDUSTRY {
            let groups: Vec<_> = (0..12).map(|i|
                json!({"name":format!("sector{i}"),"changeRate":i-5,"riseCount":i,"fallCount":2,"no":i})
            ).collect();
            return Some(json!({"groups":groups}));
        }
        if path == "/api/stock/000111/basic" {
            return Some(json!({"stockName":"Holding","fluctuationsRatio":"0.1"}));
        }
        if path.starts_with("/front-api/marketIndex/productDetail") && !path.contains("FX_JPYKRW") {
            return Some(
                json!({"result":{"closePrice":"1,234.5678","fluctuationsRatio":"3","fluctuations":0.012,
                "fluctuationsType":{"code":4}}}),
            );
        }
        None
    }

    #[test]
    fn six_views_and_wide_tile_use_reference_data() {
        let mut market = Market::default();
        let cfg =
            json!({"enabled":true,"portfolio":["000111","999999"],"sectors":["sector2","missing"]});
        let snapshots: Vec<_> = (0..6)
            .map(|view| market.fetch(view, &cfg, &naver))
            .collect();
        let rows: Vec<_> = snapshots
            .iter()
            .map(|snap| snap.quotes.as_ref().unwrap())
            .collect();
        assert_eq!(rows[0][0].name, "P");
        assert_eq!(rows[1][0].name, "Q");
        assert_eq!(rows[1][0].change, Some(-1.2));
        assert_eq!(
            rows[2]
                .iter()
                .map(|q| q.change.unwrap() as i32)
                .collect::<Vec<_>>(),
            [6, 5, 4, 3, 2, -1, -2, -3, -4, -5]
        );
        assert_eq!(rows[3][0].name, "Holding");
        assert_eq!(rows[3][1].price, "조회 실패");
        assert_eq!(rows[4][0].price, "▲2 ▼2");
        assert_eq!(rows[4][1].price, "없는 업종");
        assert_eq!(rows[5].len(), 10);
        assert_eq!(rows[5][0].value.as_deref(), Some("1,234.6"));
        assert_eq!(rows[5][1].note.as_deref(), Some("조회 실패"));
        assert_eq!(rows[5][4].value.as_deref(), Some("$1,234.57"));
        assert_eq!(rows[5][9].note.as_deref(), Some("-1.2bp"));
        for (view, snap) in snapshots.iter().enumerate() {
            let (tiles, wide) = render(view, snap);
            assert_eq!(tiles.len(), 10);
            let lines: Vec<_> = wide.0.iter().map(|line| line.0.as_str()).collect();
            assert!(lines.contains(&"KOSPI"));
            assert!(lines.contains(&"KOSDAQ"));
            assert!(lines.contains(&"▲ 66"));
            assert!(lines.contains(&"▼ 24"));
            assert!(lines.last().unwrap().starts_with(LABELS[view]));
        }
    }

    #[test]
    fn disabled_empty_and_stale_market_views() {
        let mut market = Market::default();
        let disabled = market.fetch(0, &json!({"enabled":false}), &|_| {
            panic!("disabled market performed networking")
        });
        assert!(disabled.quotes.is_none());
        let cfg = json!({"enabled":true});
        assert!(market.fetch(0, &cfg, &|_| None).quotes.is_none());
        assert!(market.fetch(3, &cfg, &|_| None).quotes.unwrap().is_empty());
        assert_eq!(market.fetch(0, &cfg, &naver).quotes.unwrap()[0].name, "P");
        market.cache[0].as_mut().unwrap().0 = Instant::now() - Duration::from_secs(61);
        assert_eq!(
            market.fetch(0, &cfg, &|_| None).quotes.unwrap()[0].name,
            "P"
        );
    }
}
