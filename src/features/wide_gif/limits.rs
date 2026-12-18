//! 올릴 수 있는 GIF의 제한과 재생 속도 계산. 기기 측정(2026-12-18, D200X) 기준이다.

/// 원본 파일 크기
pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
/// 원본 가로·세로 각각
pub const MAX_SIDE: u32 = 1024;
pub const MAX_FRAMES: usize = 120;
/// 보정한 장면 간격의 합
pub const MAX_LOOP_MS: u64 = 20_000;
/// 변환한 장면의 평균 크기가 이 값 이하이면 초당 15장으로 재생된다.
pub const SMOOTH_FRAME_BYTES: usize = 40 * 1024;
/// 변환한 장면의 평균 크기가 이 값을 넘으면 저장하지 않는다.
pub const MAX_FRAME_BYTES: usize = 80 * 1024;
/// 초당 최대 장면 수
const MAX_FPS: f64 = 15.;
/// 초당 15장의 장면 간격
const MIN_DELAY_MS: u32 = 66;
/// 간격이 이보다 짧으면 브라우저처럼 정해지지 않은 간격으로 본다.
const UNSET_BELOW_MS: u32 = 20;
const UNSET_DELAY_MS: u32 = 100;

/// 저장하지 않는 이유. `code`는 대시보드 안내 문구의 키다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Violation {
    /// 원본 파일이 크다(바이트).
    FileTooLarge(usize),
    NotGif,
    /// 해독할 수 없거나 장면이 없다.
    Broken,
    /// 원본 가로·세로가 크다.
    TooWide(u32, u32),
    TooManyFrames,
    /// 한 바퀴가 길다(밀리초, 제한을 넘은 시점까지 센 값).
    TooLong(u64),
    /// 변환한 장면의 평균이 크다(바이트).
    FramesTooLarge(usize),
}

impl Violation {
    pub fn code(&self) -> &'static str {
        match self {
            Self::FileTooLarge(_) => "file_too_large",
            Self::NotGif => "not_gif",
            Self::Broken => "broken_gif",
            Self::TooWide(..) => "gif_too_wide",
            Self::TooManyFrames => "too_many_frames",
            Self::TooLong(_) => "gif_too_long",
            Self::FramesTooLarge(_) => "frames_too_large",
        }
    }
}

/// 재생 속도 안내
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    /// 장면 간격대로 재생된다(최대 초당 15장).
    Smooth,
    /// 전송이 장면 간격보다 오래 걸려 느리게 재생된다. 예상 초당 장면 수.
    Slow(u32),
}

pub fn check_source(bytes: usize) -> Result<(), Violation> {
    if bytes > MAX_FILE_BYTES {
        return Err(Violation::FileTooLarge(bytes));
    }
    Ok(())
}

pub fn check_size(width: u32, height: u32) -> Result<(), Violation> {
    if width == 0 || height == 0 {
        return Err(Violation::Broken);
    }
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(Violation::TooWide(width, height));
    }
    Ok(())
}

/// `count`번째 장면을 읽기 전에 부른다. 121번째 장면에서 해독을 멈춘다.
pub fn check_frame_count(count: usize) -> Result<(), Violation> {
    if count > MAX_FRAMES {
        return Err(Violation::TooManyFrames);
    }
    Ok(())
}

/// 보정한 간격의 누적 합을 받는다. 제한을 넘는 순간 해독을 멈춘다.
pub fn check_length(total_ms: u64) -> Result<(), Violation> {
    if total_ms > MAX_LOOP_MS {
        return Err(Violation::TooLong(total_ms));
    }
    Ok(())
}

/// GIF에 적힌 장면 간격을 기기 재생 간격으로 보정한다.
/// 20ms 미만(0 포함)은 100ms, 66ms 미만은 66ms(초당 15장)로 본다.
pub fn delay_ms(written: u32) -> u32 {
    if written < UNSET_BELOW_MS {
        UNSET_DELAY_MS
    } else {
        written.max(MIN_DELAY_MS)
    }
}

/// 와이드 키(`0x000d`)로 장면 하나를 보내는 데 걸리는 예상 시간(ms).
/// 측정값: 약 12ms + 장면 1KB당 1.2ms.
pub fn transfer_ms(bytes: usize) -> f64 {
    12. + 1.2 * bytes as f64 / 1024.
}

/// 변환한 장면의 평균 크기로 재생 속도를 판정한다. 80KB를 넘으면 거절한다.
pub fn speed(average_bytes: usize) -> Result<Speed, Violation> {
    if average_bytes > MAX_FRAME_BYTES {
        return Err(Violation::FramesTooLarge(average_bytes));
    }
    if average_bytes <= SMOOTH_FRAME_BYTES {
        return Ok(Speed::Smooth);
    }
    let fps = (1000. / transfer_ms(average_bytes)).min(MAX_FPS).floor();
    Ok(Speed::Slow(fps as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_limits_are_inclusive_at_the_boundary() {
        assert_eq!(check_source(MAX_FILE_BYTES), Ok(()));
        assert_eq!(
            check_source(MAX_FILE_BYTES + 1),
            Err(Violation::FileTooLarge(MAX_FILE_BYTES + 1))
        );
        assert_eq!(check_size(1024, 1024), Ok(()));
        assert_eq!(check_size(1025, 10), Err(Violation::TooWide(1025, 10)));
        assert_eq!(check_size(10, 1025), Err(Violation::TooWide(10, 1025)));
        assert_eq!(check_size(0, 10), Err(Violation::Broken));
        assert_eq!(check_frame_count(120), Ok(()));
        assert_eq!(check_frame_count(121), Err(Violation::TooManyFrames));
        assert_eq!(check_length(20_000), Ok(()));
        assert_eq!(check_length(20_001), Err(Violation::TooLong(20_001)));
    }

    #[test]
    fn delays_are_capped_at_fifteen_per_second_and_unset_ones_take_a_tenth() {
        assert_eq!(delay_ms(0), 100);
        assert_eq!(delay_ms(10), 100);
        assert_eq!(delay_ms(19), 100);
        assert_eq!(delay_ms(20), 66);
        assert_eq!(delay_ms(40), 66);
        assert_eq!(delay_ms(66), 66);
        assert_eq!(delay_ms(70), 70);
        assert_eq!(delay_ms(1000), 1000);
    }

    #[test]
    fn frame_size_decides_between_smooth_slow_and_refused() {
        assert_eq!(speed(0), Ok(Speed::Smooth));
        assert_eq!(speed(40 * 1024), Ok(Speed::Smooth));
        assert_eq!(speed(40 * 1024 + 1), Ok(Speed::Slow(15)));
        assert_eq!(speed(60 * 1024), Ok(Speed::Slow(11)));
        assert_eq!(speed(80 * 1024), Ok(Speed::Slow(9)));
        assert_eq!(
            speed(80 * 1024 + 1),
            Err(Violation::FramesTooLarge(80 * 1024 + 1))
        );
        // 측정: 39KB 48ms, 72KB 91ms. 예상은 그보다 조금 길게 잡는다(12ms 안쪽).
        for (kb, measured) in [(39, 48.), (72, 91.)] {
            let expected = transfer_ms(kb * 1024);
            assert!((measured..measured + 12.).contains(&expected), "{kb}KB");
        }
    }
}
