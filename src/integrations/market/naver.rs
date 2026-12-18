use super::{cache::Industries, parser::*};
use crate::{
    features::market::{valid_code, Index, MarketView, Quote, Settings, INDICATORS, VIEWS},
    util::{list, text},
};
use serde_json::Value;
use std::{collections::HashSet, time::Duration};

pub(super) type Get<'a> = dyn Fn(&str) -> Option<Value> + Sync + 'a;

pub(super) fn client() -> impl Fn(&str) -> Option<Value> + Sync {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build();
    move |path| {
        agent
            .get(&format!("https://m.stock.naver.com{path}"))
            .set("User-Agent", "Mozilla/5.0")
            .call()
            .ok()?
            .into_json()
            .ok()
    }
}

pub(super) fn industries(get: &Get) -> Option<Industries> {
    let mut seen = HashSet::new();
    let mut result = Industries {
        rows: vec![],
        breadth: (0, 0),
        complete: false,
    };
    // Bound pagination even if a server ignores page or keeps returning a next flag.
    for page in 1..=20 {
        let Some(data) = get(&format!("/api/stocks/industry?page={page}&pageSize=100")) else {
            break;
        };
        let groups = list(&data["groups"]);
        if groups.is_empty() {
            break;
        }
        let before = result.rows.len();
        for row in groups {
            let name = row["name"].as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            if seen.insert(name.to_owned()) {
                result.breadth.0 += count(&row["riseCount"]);
                result.breadth.1 += count(&row["fallCount"]);
                result.rows.push(group(row));
            }
        }
        let total = ["totalCount", "total", "totalElements"]
            .iter()
            .find_map(|k| data[k].as_u64());
        let more = data["hasNext"]
            .as_bool()
            .or_else(|| data["isLast"].as_bool().map(|b| !b))
            .or_else(|| data["totalPages"].as_u64().map(|n| page < n));
        if total.is_some_and(|n| n == result.rows.len() as u64) && more != Some(true)
            || total.is_none() && more == Some(false)
        {
            result.complete = true;
            break;
        }
        if result.rows.len() == before
            || more == Some(false)
            || (more.is_none() && total.is_none() && groups.len() < 100)
        {
            break;
        }
    }
    (!result.rows.is_empty()).then_some(result)
}

pub(super) fn indices(get: &Get) -> Vec<Index> {
    ["KOSPI", "KOSDAQ"]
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
        .collect()
}

fn indicator_request(id: &str) -> (&'static str, &'static str) {
    match id {
        "usd_krw" => ("exchange", "FX_USDKRW"),
        "jpy100_krw" => ("exchange", "FX_JPYKRW"),
        "eur_krw" => ("exchange", "FX_EURKRW"),
        "dxy" => ("exchange", ".DXY"),
        "wti" => ("energy", "CLcv1"),
        "brent" => ("energy", "LCOcv1"),
        "gold" => ("metals", "GCcv1"),
        "silver" => ("metals", "SIcv1"),
        "us_10y" => ("bond", "US10YT=RR"),
        "us_2y" => ("bond", "US2YT=RR"),
        "cny_krw" => ("exchange", "FX_CNYKRW"),
        "kr_3y" => ("bond", "KR3YT=RR"),
        "kr_10y" => ("bond", "KR10YT=RR"),
        _ => unreachable!("unregistered indicator"),
    }
}

// Join in selection order, keeping a failed request in its own slot.
fn ordered<T: Sync>(items: &[T], fetch: impl Fn(&T) -> Quote + Sync) -> Vec<Quote> {
    std::thread::scope(|s| {
        items
            .chunks(5)
            .flat_map(|chunk| {
                let tasks: Vec<_> = chunk.iter().map(|item| s.spawn(|| fetch(item))).collect();
                tasks
                    .into_iter()
                    .map(|task| task.join().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

pub(super) fn quotes(view: usize, settings: &Settings, get: &Get) -> Option<Vec<Quote>> {
    Some(match VIEWS[view] {
        MarketView::Top | MarketView::Kosdaq => {
            let name = if VIEWS[view] == MarketView::Top {
                "KOSPI"
            } else {
                "KOSDAQ"
            };
            get(&format!(
                "/api/stocks/marketValue/{name}?page=1&pageSize=16"
            ))?["stocks"]
                .as_array()?
                .iter()
                .filter(|r| r["stockEndType"] == "stock")
                .take(10)
                .map(|r| quote(r, text(&r["itemCode"])))
                .collect()
        }
        MarketView::Portfolio => ordered(&settings.portfolio, |code| {
            valid_code(code)
                .then(|| get(&format!("/api/stock/{code}/basic")))
                .flatten()
                .filter(|d| d["stockName"].is_string() || d["closePrice"].is_string())
                .map(|d| quote(&d, code))
                .unwrap_or_else(|| Quote {
                    name: code.clone(),
                    code: code.clone(),
                    price: "조회 실패".into(),
                    unavailable: true,
                    ..Default::default()
                })
        }),
        MarketView::Macro => ordered(&settings.indicators, |&i| {
            let item = INDICATORS[i];
            let (category, code) = indicator_request(item.id);
            let path = format!(
                "/front-api/marketIndex/productDetail?category={category}&reutersCode={code}"
            );
            indicator(item, get(&path))
        }),
        MarketView::Movers | MarketView::Sectors => return None,
    })
}
