//! 와이드 키(14번) GIF: 제한 값, 장면 간격 보정, 맞추기 계산과 재생 모델.
//!
//! 순수 규칙만 둔다. GIF 해독과 PNG 인코딩, 파일 저장은 `integrations::wide_gif`가 맡는다.

mod fit;
mod limits;
mod model;

pub use fit::{fit, Fit};
pub use limits::{
    check_frame_count, check_length, check_size, check_source, delay_ms, speed, transfer_ms, Speed,
    Violation, MAX_FILE_BYTES, MAX_FRAMES, MAX_FRAME_BYTES, MAX_LOOP_MS, MAX_SIDE,
    SMOOTH_FRAME_BYTES,
};
pub use model::{Animation, Failure, Loaded, Report};

/// 와이드 키 화면 크기
pub const WIDTH: u32 = 458;
pub const HEIGHT: u32 = 196;
/// 프로필 `clock_style`에서 GIF를 고르는 값
pub const STYLE: &str = "gif";
/// 프로필 폴더 안의 GIF 파일 이름. 설정의 `wide_gif`에 적힌다.
pub const FILE: &str = "wide.gif";
