//! 기능별 모듈. 공급자 입출력과 공통 모델·계산·표시를 기능 안에서 나눈다.

pub mod market;
pub mod usage;
pub mod wide_gif;

/// 사용량·머신·증시의 기본 조회 주기. 요약에도 같은 간격을 표시한다.
pub const REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);
