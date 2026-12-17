//! 서비스별 원본 읽기, 파싱, 오류 해석, 공통 모델 변환. 만료 규칙도 공급자마다 따로 둔다.

pub mod agy;
pub mod claude;
pub mod codex;

use super::model::Limit;
use crate::util::{number, timestamp};
use serde_json::Value;

/// 사용률(%)과 리셋 시각을 담은 기간 하나를 읽는다.
fn used(d: &Value, percent: &str, reset: &str, span: i64) -> Limit {
    Limit {
        remaining: number(&d[percent]).map(|v| 1. - v / 100.),
        reset: timestamp(&d[reset]),
        span,
    }
}
