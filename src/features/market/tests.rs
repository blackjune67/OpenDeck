use super::*;
use serde_json::json;

#[test]
fn compatibility_preserves_explicit_empty_sectors_and_filters_unknown_ids() {
    for (index, view) in VIEWS.into_iter().enumerate() {
        assert_eq!(view as usize, index);
    }
    let defaults = Settings::read(&json!({}));
    assert_eq!(defaults.views, [0, 1, 2, 3, 4, 5]);
    assert_eq!(defaults.sectors, SECTORS);
    assert_eq!(defaults.indicators, (0..10).collect::<Vec<_>>());
    let legacy = json!({"sectors":[],"views":["unlisted","macro","macro","top"],"macro":["bad"],"movers_count":7});
    let cfg = Settings::read(&legacy);
    assert!(cfg.sectors.is_empty());
    assert_eq!(cfg.views, [5, 0]);
    assert_eq!(cfg.indicators, defaults.indicators);
    assert_eq!(cfg.movers_count, 5);
    assert_eq!(Settings::read(&json!({"views":[]})).views, defaults.views);
    assert_eq!(
        Settings::read(&json!({"portfolio":vec!["123";11]}))
            .portfolio
            .len(),
        10
    );
}
#[test]
fn movers_are_stable_and_do_not_repeat_short_samples() {
    let quotes: Vec<_> = [Some(0.), Some(2.), None, Some(2.), Some(-1.), Some(1.)]
        .into_iter()
        .enumerate()
        .map(|(i, change)| Quote {
            name: i.to_string(),
            change,
            ..Default::default()
        })
        .collect();
    let ranked = movers(&quotes, 3);
    let slots: Vec<_> = slots(2, &ranked, 3)
        .map(|(i, q)| (i, q.name.as_str()))
        .collect();
    assert_eq!(slots, [(0, "1"), (1, "3"), (2, "5"), (5, "0"), (6, "4")]);
    assert_eq!(
        movers(&quotes, 1)
            .iter()
            .map(|q| q.name.as_str())
            .collect::<Vec<_>>(),
        ["1", "4"]
    );
}
