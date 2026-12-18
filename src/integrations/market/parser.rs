use crate::{
    features::market::{Indicator, Quote},
    util::{number, text},
};
use serde_json::Value;
pub(super) fn ratio(d: &Value, key: &str) -> Option<f64> {
    let v = number(&d[key])?;
    let code = number(&d["compareToPreviousPrice"]["code"])
        .or_else(|| number(&d["fluctuationsType"]["code"]));
    Some(if matches!(code, Some(4. | 5.)) && v > 0. {
        -v
    } else {
        v
    })
}
pub(super) fn quote(d: &Value, code: &str) -> Quote {
    Quote {
        unavailable: d["closePrice"].is_null() && d["fluctuationsRatio"].is_null(),
        name: d["stockName"].as_str().unwrap_or(code).into(),
        change: ratio(d, "fluctuationsRatio"),
        price: text(&d["closePrice"]).into(),
        code: code.into(),
        ..Quote::default()
    }
}
pub(super) fn group(d: &Value) -> Quote {
    Quote {
        unavailable: d["changeRate"].is_null()
            && d["riseCount"].is_null()
            && d["fallCount"].is_null(),
        name: text(&d["name"]).trim().into(),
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
pub(super) fn count(v: &Value) -> i64 {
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
pub(super) fn indicator(item: Indicator, data: Option<Value>) -> Quote {
    let Indicator {
        label: name,
        id: code,
        unit: fmt,
        ..
    } = item;
    let mut q = Quote {
        name: name.into(),
        code: code.into(),
        value: Some("-".into()),
        ..Quote::default()
    };
    let Some(result) = data.and_then(|v| v.get("result").cloned()) else {
        q.note = Some("조회 실패".into());
        q.unavailable = true;
        return q;
    };
    q.change = ratio(&result, "fluctuationsRatio");
    let Some(price) = number(&result["closePrice"]) else {
        q.note = Some("조회 실패".into());
        q.unavailable = true;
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
        "krw_2dp" => (grouped(price, 2), signed(q.change)),
        "usd" => (format!("${}", grouped(price, 2)), signed(q.change)),
        _ => (grouped(price, 2), signed(q.change)),
    };
    q.value = Some(value);
    q.note = Some(note);
    q
}
