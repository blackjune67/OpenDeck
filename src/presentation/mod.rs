//! 화면 구성: 기본 화면, 키 오버레이, 번역을 조합한다. 기기 전송과 별개로 시험할 수 있다.

pub mod keys;
pub mod layout;
mod overlay;

use crate::app::App;
use crate::deck::{Tiles, Wide};
use crate::locale;

/// 한 번의 화면 구성 결과
pub struct Composed {
    /// 키 할당을 덮기 전의 번역된 기본 타일. 웹 화면의 원본이다.
    pub original: Tiles,
    /// 키 할당과 번역까지 반영해 기기에 보내는 타일
    pub tiles: Tiles,
    pub wide: Wide,
}

pub fn compose(app: &App, now: i64, blink: bool) -> Composed {
    let (mut original, mut wide) = layout::page(app, now, blink);
    let mut tiles = original.clone();
    overlay::inputs(app, &mut tiles, &mut wide);
    locale::render(&mut tiles, &mut wide, app.en());
    locale::render(&mut original, &mut Wide::default(), app.en());
    Composed {
        original,
        tiles,
        wide,
    }
}

/// 기기에 보내는 최종 화면
pub fn render(app: &App, now: i64, blink: bool) -> (Tiles, Wide) {
    let Composed { tiles, wide, .. } = compose(app, now, blink);
    (tiles, wide)
}
