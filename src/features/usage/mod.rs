//! 사용량: 공급자별 입출력([`providers`])과 공통 모델·계산·표시를 나눈다.
//! 화면과 런타임은 서비스별 CLI나 응답 형식을 모른다.
//!
//! 공급자를 더할 때 바꾸는 곳: `providers/`의 새 파일, [`service`]의 등록 목록과
//! `CONFIG_KEYS`, 웹 상태가 필요하면 `dashboard`의 개별 경로.

mod calculation;
mod model;
pub mod providers;
mod render;
mod service;

#[cfg(test)]
pub mod fake;
#[cfg(test)]
mod tests;

pub use model::{Llm, ProviderId};
pub use render::{column, detail, has_back_key, render};
pub use service::{fixtures, UsageService, CONFIG_KEYS};
