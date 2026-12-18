use crate::presentation::market::render;
const INDUSTRY: &str = "/api/stocks/industry?page=1&pageSize=100";
use super::*;
use serde_json::json;
use std::time::Duration;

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
        return Some(json!({"groups":groups,"totalCount":12}));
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
    let market = Market::default();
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
        let (tiles, wide) = render(view, snap, &Settings::read(&cfg));
        assert_eq!(tiles.len(), 10);
        let lines: Vec<_> = wide.0.iter().map(|line| line.0.as_str()).collect();
        assert!(lines.contains(&"KOSPI"));
        assert!(lines.contains(&"KOSDAQ"));
        assert!(lines.contains(&"▲ 66"));
        assert!(lines.contains(&"▼ 24"));
        assert!(lines.last().unwrap().starts_with(VIEWS[view].label()));
    }
}

#[test]
fn disabled_empty_and_stale_market_views() {
    let market = Market::default();
    let disabled = market.fetch(0, &json!({"enabled":false}), &|_| {
        panic!("disabled market performed networking")
    });
    assert!(disabled.quotes.is_none());
    let cfg = json!({"enabled":true});
    assert!(market.fetch(0, &cfg, &|_| None).quotes.is_none());
    assert!(market.fetch(3, &cfg, &|_| None).quotes.unwrap().is_empty());
    assert_eq!(market.fetch(0, &cfg, &naver).quotes.unwrap()[0].name, "P");
    market.cache[0].lock().unwrap().as_mut().unwrap().0 = Instant::now() - Duration::from_secs(61);
    assert_eq!(
        market.fetch(0, &cfg, &|_| None).quotes.unwrap()[0].name,
        "P"
    );
}

#[test]
fn requests_share_industry_data_and_retry_without_losing_good_names() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let market = Market::default();
    assert_eq!(market.sectors(), cache::empty("disabled"));
    assert_eq!(
        market.industries.load(|| None).response(),
        cache::empty("unavailable")
    );
    let calls = AtomicUsize::new(0);
    let get = |path: &str| {
        if path == INDUSTRY {
            calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
        }
        naver(path)
    };
    let cfg = json!({"enabled":true,"sectors":["sector2"]});
    let first = std::thread::scope(|s| {
        let movers = s.spawn(|| market.fetch(2, &cfg, &get));
        let sectors = s.spawn(|| market.fetch(4, &cfg, &get));
        let names = market
            .industries
            .load(|| naver::industries(&get))
            .response();
        assert_eq!(movers.join().unwrap().breadth, (66, 24));
        assert_eq!(sectors.join().unwrap().quotes.unwrap()[0].name, "sector2");
        names
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(first["complete"], true);
    market.industries.expire();
    let stale = market
        .industries
        .load(|| naver::industries(&|_| Some(json!({"groups":[]}))))
        .response();
    assert_eq!(stale["state"], "stale");
    assert_eq!(stale["updated_at"], first["updated_at"]);
    assert_eq!(stale["names"], first["names"]);
    assert_eq!(
        market
            .industries
            .load(|| naver::industries(&get))
            .response()["state"],
        "fresh"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn sector_pages_deduplicate_and_unknown_totals_never_confirm_missing_names() {
    let fetch = |path: &str| {
        Some(if path == INDUSTRY {
            json!({"groups":[{"name":"은행"},{"name":"호텔,레스토랑,레저"}],"totalCount":3})
        } else {
            json!({"groups":[{"name":"은행"},{"name":"자동차"}],"totalCount":3})
        })
    };
    let data = naver::industries(&fetch).unwrap();
    assert!(data.complete);
    assert_eq!(data.rows.len(), 3);
    assert_eq!(data.rows[1].name, "호텔,레스토랑,레저");
    let partial =
        naver::industries(&|path| if path == INDUSTRY { fetch(path) } else { None }).unwrap();
    assert!(!partial.complete);
    let unknown = naver::industries(&|_| Some(json!({"groups":[{"name":"은행"}]}))).unwrap();
    assert!(!unknown.complete);
}

#[test]
fn selected_indicators_keep_order_and_failures_without_fetching_other_products() {
    let calls = Mutex::new(Vec::new());
    let market = Market::default();
    let cfg = json!({"enabled":true,"macro":["gold","jpy100_krw","us_2y"]});
    let snapshot = market.fetch(5, &cfg, &|path| {
        if path.starts_with("/front-api/") {
            calls.lock().unwrap().push(path.to_string())
        }
        naver(path)
    });
    let quotes = snapshot.quotes.unwrap();
    assert_eq!(calls.lock().unwrap().len(), 3);
    assert_eq!(quotes[0].name, "Gold");
    assert!(quotes[1].unavailable);
    assert_eq!(quotes[2].name, "US 2Y");
    let next = market.fetch(5, &json!({"enabled":true,"macro":["wti"]}), &naver);
    assert_eq!(next.quotes.unwrap()[0].name, "WTI");
}

#[test]
fn additional_indicators_are_opt_in_and_keep_units_and_direction() {
    let cfg = json!({"enabled":true,"macro":["cny_krw","kr_3y","kr_10y"]});
    let data=Market::default().fetch(5,&cfg,&|path|{
        let (price,delta,ratio,sign)=if path.ends_with("FX_CNYKRW"){
            ("200.25","0.40","0.20","2")
        }else if path.ends_with("KR3YT=RR"){
            ("3.5560","0.0530","1.51","5")
        }else if path.ends_with("KR10YT=RR"){
            ("3.6820","0.0490","1.35","2")
        }else{return None};
        Some(json!({"result":{"closePrice":price,"fluctuations":delta,"fluctuationsRatio":ratio,"fluctuationsType":{"code":sign}}}))
    });
    let rows = data.quotes.unwrap();
    assert_eq!(rows[0].value.as_deref(), Some("200.25"));
    assert_eq!(rows[0].note.as_deref(), Some("+0.20%"));
    assert_eq!(rows[1].value.as_deref(), Some("3.556%"));
    assert_eq!(rows[1].note.as_deref(), Some("-5.3bp"));
    assert_eq!(rows[2].note.as_deref(), Some("+4.9bp"));
}
