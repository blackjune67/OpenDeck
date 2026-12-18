//! 스냅샷과 웹 화면이 함께 쓰는 키 14개의 JSON 표현

use crate::deck::{Tiles, Wide};
use serde_json::{json, Value};

/// 키 순서대로, 공백을 한 칸으로 정규화한 글자만 담는다.
pub fn screen_keys(tiles: &Tiles) -> Vec<Value> {
    let normalize = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    (0..14).map(|i|{
        let tile=tiles.get(&i).cloned().unwrap_or_default();
        json!({"slot":format!("btn:{i}"),"header":normalize(&tile.header),"title":normalize(&tile.title),"sub":normalize(&tile.sub),"image":false})
    }).collect()
}

/// The keys as the device shows them: like [`screen_keys`], but the wide key (14) is named
/// by the text drawn on its wide picture, which is what the deck and the dashboard show
/// there. A wide picture without text (a bare shape) keeps the tile's text.
pub fn drawn_keys(tiles: &Tiles, wide: &Wide) -> Vec<Value> {
    let mut keys = screen_keys(tiles);
    let lines: Vec<String> = wide
        .0
        .iter()
        .map(|line| line.0.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty())
        .collect();
    if let Some((title, rest)) = lines.split_first() {
        keys[13]["header"] = json!("");
        keys[13]["title"] = json!(title);
        keys[13]["sub"] = json!(rest.join(" "));
    }
    keys
}
