//! 맞추기: 그림 전체가 보이게 비율을 지켜 키우거나 줄이고, 가운데에 둔다.
use super::{HEIGHT, WIDTH};

/// 458×196 화면 안에서 그림이 놓일 자리. 나머지는 여백 색으로 채운다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub fn fit(width: u32, height: u32) -> Fit {
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let scale = (f64::from(WIDTH) / w).min(f64::from(HEIGHT) / h);
    let width = ((w * scale).round() as u32).clamp(1, WIDTH);
    let height = ((h * scale).round() as u32).clamp(1, HEIGHT);
    Fit {
        x: (WIDTH - width) / 2,
        y: (HEIGHT - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_picture_stays_visible_and_centered() {
        // 권장 크기와 그 두 배는 여백 없이 꽉 찬다.
        for (w, h) in [(458, 196), (916, 392)] {
            assert_eq!(
                fit(w, h),
                Fit {
                    x: 0,
                    y: 0,
                    width: 458,
                    height: 196
                }
            );
        }
        // 정사각형은 높이에 맞추고 양옆을 비운다.
        assert_eq!(
            fit(480, 480),
            Fit {
                x: 131,
                y: 0,
                width: 196,
                height: 196
            }
        );
        // 아주 넓은 그림은 너비에 맞추고 위아래를 비운다.
        assert_eq!(
            fit(1000, 100),
            Fit {
                x: 0,
                y: 75,
                width: 458,
                height: 46
            }
        );
        // 작은 그림도 화면에 맞게 키운다.
        assert_eq!(
            fit(100, 50),
            Fit {
                x: 33,
                y: 0,
                width: 392,
                height: 196
            }
        );
        let thin = fit(1, 1024);
        assert!(thin.width >= 1 && thin.x + thin.width <= 458);
    }
}
