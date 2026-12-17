//! 잔여율, 추천, 다음 리셋, 주간 페이스와 예측. 현재 시각은 인자로 받는다.

use super::model::{Limit, Llm};

impl Llm {
    /// 남은 비율이 가장 적은 기간
    pub(super) fn binding(&self) -> Option<Limit> {
        self.windows
            .into_iter()
            .filter(|l| l.remaining.is_some())
            .min_by(|a, b| a.remaining.unwrap().total_cmp(&b.remaining.unwrap()))
    }
}

/// 경과 시간 대비 사용량의 차이(%p). 양수면 빠르다.
pub(super) fn pace(l: Limit, now: i64) -> Option<f64> {
    Some((1. - l.remaining? - (1. - (l.reset? - now) as f64 / l.span as f64).clamp(0., 1.)) * 100.)
}

#[derive(Clone, Copy)]
pub(super) enum Forecast {
    /// 리셋 전에 바닥난다: 남은 시간(시)
    Fast(f64),
    /// 리셋 때 남는다: 남는 비율
    Waste(f64),
}

/// 지금 속도로 리셋 전에 바닥나는지, `waste`이면 리셋 때 많이 남는지
pub(super) fn forecast(l: Limit, now: i64, waste: bool) -> Option<Forecast> {
    let remain = l.remaining?;
    let span = l.span as f64;
    let left = (l.reset? - now) as f64;
    if left <= 0. || left > span {
        return None;
    }
    let elapsed = span - left;
    let rate = if elapsed > 0. {
        (1. - remain) / elapsed
    } else {
        0.
    };
    if elapsed >= 0.1 * span && 1. - remain >= 0.05 && rate > 0. && remain / rate < left * 0.9 {
        return Some(Forecast::Fast(remain / rate / 3600.));
    }
    let surplus = remain - rate * left;
    (waste && left <= 0.35 * span && surplus >= 0.3).then_some(Forecast::Waste(surplus))
}

/// 가장 먼저 닥치는 예측. 바닥 예측이 남음 예측보다 앞선다.
pub(super) fn urgent(m: &Llm, now: i64) -> Option<Forecast> {
    m.windows
        .into_iter()
        .enumerate()
        .filter_map(|(i, l)| forecast(l, now, i == 1))
        .min_by(|a, b| {
            let priority = |f: &Forecast| match f {
                Forecast::Fast(h) => *h,
                Forecast::Waste(_) => f64::INFINITY,
            };
            priority(a).total_cmp(&priority(b))
        })
}

/// 지금 쓰기 좋은 서비스: 가장 적게 남은 기간끼리 비교해 가장 여유 있는 쪽. 같으면 앞쪽.
pub(super) fn recommend(llms: &[Llm]) -> Option<(&Llm, f64)> {
    llms.iter()
        .filter_map(|m| m.binding().map(|l| (m, l.remaining.unwrap())))
        .reduce(|a, b| if b.1 > a.1 { b } else { a })
}

/// 아직 다 남지 않은 기간 가운데 가장 먼저 오는 리셋
pub(super) fn next_reset(llms: &[Llm], now: i64) -> Option<(&'static str, i64)> {
    llms.iter()
        .flat_map(|m| {
            m.windows.into_iter().filter_map(|l| {
                l.reset
                    .filter(|t| *t > now && l.remaining.unwrap_or(0.) < 0.999)
                    .map(|t| (m.name, t))
            })
        })
        .min_by_key(|(_, t)| *t)
}
