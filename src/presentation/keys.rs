//! 스냅샷과 웹 화면이 함께 쓰는 키 14개의 JSON 표현

use crate::deck::Tiles;
use serde_json::{json, Value};

/// 키 순서대로, 공백을 한 칸으로 정규화한 글자만 담는다.
pub fn screen_keys(tiles: &Tiles) -> Vec<Value> {
    let normalize = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    (0..14).map(|i|{
        let tile=tiles.get(&i).cloned().unwrap_or_default();
        json!({"slot":format!("btn:{i}"),"header":normalize(&tile.header),"title":normalize(&tile.title),"sub":normalize(&tile.sub),"image":false})
    }).collect()
}
