use crate::{
    deck::{Tiles, Wide},
    util,
};
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use std::{process::Command, sync::LazyLock};

#[derive(Deserialize)]
struct Tables {
    words: Vec<(String, String)>,
    patterns: Vec<(String, String)>,
}
type Rules = (Vec<(String, String)>, Vec<(Regex, String)>);
static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let t: Tables = serde_json::from_str(include_str!("translations.json")).unwrap();
    let patterns = t
        .patterns
        .into_iter()
        .map(|(r, s)| (Regex::new(&r).unwrap(), s))
        .collect();
    (t.words, patterns)
});
pub fn english(cfg: &Value) -> bool {
    match util::text(&cfg["ui_lang"]) {
        "ko" => false,
        "en" => true,
        _ => {
            let out = util::output(util::run(
                Command::new("defaults").args(["read", "-g", "AppleLanguages"]),
                "",
                3,
            ));
            let first = Regex::new(r#""?([A-Za-z]{2,3})[-_"\s]"#).unwrap();
            let lang = out
                .as_deref()
                .and_then(|s| first.captures(s))
                .map(|m| m[1].to_owned())
                .unwrap_or_else(|| {
                    std::env::var("LC_ALL")
                        .or_else(|_| std::env::var("LANG"))
                        .unwrap_or_default()
                });
            !lang.to_lowercase().starts_with("ko")
        }
    }
}
fn translate(s: &mut String) {
    if !s.contains(|c: char| ('가'..='힣').contains(&c)) {
        return;
    }
    if let Some((_, en)) = [
        "월요일",
        "화요일",
        "수요일",
        "목요일",
        "금요일",
        "토요일",
        "일요일",
    ]
    .into_iter()
    .zip([
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ])
    .find(|(ko, _)| *ko == s)
    {
        *s = en.into();
        return;
    }
    static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)월 (\d+)일").unwrap());
    *s = DATE
        .replace_all(s.as_str(), |m: &regex::Captures<'_>| {
            let month = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            m[1].parse::<usize>()
                .ok()
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| month.get(i))
                .map_or_else(|| m[0].to_string(), |name| format!("{name} {}", &m[2]))
        })
        .into_owned();
    for (pat, replace) in &RULES.1 {
        if let std::borrow::Cow::Owned(v) = pat.replace_all(s, replace.as_str()) {
            *s = v;
        }
    }
    for (ko, en) in &RULES.0 {
        if s.contains(ko.as_str()) {
            *s = s.replace(ko, en);
        }
    }
}
pub fn render(tiles: &mut Tiles, wide: &mut Wide, en: bool) {
    if !en {
        return;
    }
    for tile in tiles.values_mut() {
        if !tile.raw_header {
            translate(&mut tile.header);
        }
        if tile.folder_color.is_none() {
            translate(&mut tile.title);
        }
        translate(&mut tile.sub);
        for (label, _, _, val) in &mut tile.bars {
            translate(label);
            translate(val);
        }
    }
    for line in &mut wide.0 {
        translate(&mut line.0);
    }
}
