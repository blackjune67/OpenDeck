use super::input::{ARM, LONG};
use super::*;
use crate::deck::{self, Event};
use crate::features::market;
use crate::features::usage::{self as limits, fake::Fake, ProviderId};
use crate::integrations::machines;
use crate::presentation::render;
use crate::system::controls::{self, Action};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn button(index: u8, action: u8) -> Event {
    Event {
        index,
        action,
        encoder: false,
    }
}

impl App {
    /// Advance a real down event to the long-press threshold without sleeping.
    pub(crate) fn elapse_wide_hold(&mut self) {
        *self.presses.pressed.get_mut(&13).expect("wide key down") -= LONG;
    }
}

fn folder_app() -> App {
    let blank = json!(vec![""; 10]);
    let mut pages = json!([blank]);
    pages[0][0] = json!({"name":"Tools","pages":[blank]});
    pages[0][0]["pages"][0][0] = json!("stocks");
    App::new(json!({"ui_lang":"en","profiles":{"active":"A","items":[
        {"id":"A","home_pages":pages,"assignments":{"btn:10":"volume_down","btn:12":"volume_up"},
         "physical":{"knob:0:press":"profile:B"}},
        {"id":"B","home_pages":[["media_next","","","","","","","","",""]]}
    ]}}))
}

#[test]
fn folder_opens_on_down_and_does_not_trigger_the_same_slot_inside() {
    for extra in [false, true] {
        let mut app = folder_app();
        for action in [1, 1, 0] {
            assert!(app.handle(button(0, action), extra).is_empty());
            assert_eq!(app.nav.folder_path, [(0, 0)]);
            assert_eq!(app.nav.page, Page::Home);
        }
        app.handle(button(0, 1), extra);
        app.handle(button(0, 0), extra);
        assert_eq!(app.nav.page, Page::Stocks);
        app.reset_home();
        app.handle(button(0, 0), extra);
        assert_eq!(app.nav.folder_path, [(0, 0)]);
    }
}

#[test]
fn duplicate_releases_never_launch_a_folder_app_and_up_restores_page_two() {
    for extra_inputs in [false, true] {
        for format in [1, 2] {
            let blank = json!(vec![""; 10]);
            let mut child = blank.clone();
            child[4] = json!({"type":"app","name":"Example","path":"/synthetic/Example.app"});
            let mut home = blank.clone();
            home[4] = json!({"name":"Dev","pages":[child]});
            let mut app = App::new(
                json!({"layout_format":format,"profiles":{"active":"A","items":[
                    {"id":"A","home_pages":[blank,home]}
                ]}}),
            );
            app.press(12, Duration::ZERO);
            assert_eq!(app.nav.layout_page, 1);
            let mut events = vec![button(4, 1), button(4, 1), button(4, 0), button(4, 0)];
            crate::deck::dedup_releases(&mut events);
            for event in events {
                assert!(app.handle(event, extra_inputs).is_empty());
            }
            assert_eq!(app.nav.folder_path, [(1, 4)]);
            app.press(13, LONG - Duration::from_millis(1));
            assert_eq!(app.nav.folder_path, [(1, 4)]);
            app.handle(button(13, 1), extra_inputs);
            app.presses.pressed.insert(13, Instant::now() - LONG);
            app.handle(button(13, 1), extra_inputs);
            app.handle(button(13, 0), extra_inputs);
            assert!(app.nav.folder_path.is_empty());
            assert_eq!(app.nav.layout_page, 1);
        }
    }
}

#[test]
fn clock_hold_goes_up_one_level() {
    let mut app = folder_app();
    app.press(0, Duration::ZERO);
    for page in [Page::Summary, Page::Machines, Page::Limits] {
        app.go(page);
        app.press(13, LONG - Duration::from_millis(1));
        assert_eq!(app.nav.page, page);
        app.press(13, LONG);
        assert_eq!(app.nav.page, Page::Home);
        assert_eq!(app.nav.folder_path, [(0, 0)]);
    }
    app.handle(button(13, 1), false);
    app.presses.pressed.insert(13, Instant::now() - LONG);
    app.handle(button(13, 0), false);
    assert!(app.nav.folder_path.is_empty());
    app.press(13, LONG);
    assert_eq!(app.nav.page, Page::Home);
}

#[test]
fn wide_style_and_hold_leave_dedicated_panels_and_overrides_intact() {
    let mut app = folder_app();
    app.data.llms = limits::fixtures(&json!({}));
    for page in Page::ALL {
        app.go(page);
        if page == Page::Limits {
            app.nav.limit_focus = Some(ProviderId::CLAUDE);
        }
        let dedicated = matches!(page, Page::Stocks | Page::Limits | Page::MachineDetail);
        app.cfg["profiles"]["items"][0]["clock_style"] = json!("classic");
        let original = render(&app, 0).1;
        for style in &crate::presentation::clock::STYLES[1..] {
            app.cfg["profiles"]["items"][0]["clock_style"] = json!(style);
            let wide = render(&app, 0).1;
            assert_eq!(original == wide, dedicated, "{style} on {page:?}");
            if dedicated && page != Page::Stocks {
                assert!(app.press(13, LONG).is_empty());
                assert_eq!(app.nav.page, page);
            } else if page == Page::Summary {
                app.go(Page::Home);
                assert_eq!(wide, render(&app, 0).1, "{style}");
                app.go(Page::Summary);
            }
        }
    }
    app.go(Page::Summary);
    app.message("Test", vec![], 10);
    app.handle(button(13, 1), false);
    assert!(!app.presses.pressed.contains_key(&13));
    app.toast = None;
    app.handle(button(13, 0), false);
    app.handle(button(13, 1), false);
    app.presses.pressed.insert(13, Instant::now() - LONG);
    app.message("Interrupted", vec![], 10);
    app.toast = None;
    app.handle(button(13, 0), false);
    assert_eq!(app.nav.page, Page::Summary);
    app.go(Page::Home);
    for action in ["none", "volume_up"] {
        app.cfg["profiles"]["items"][0]["assignments"]["btn:13"] = json!(action);
        let intents = app.handle(button(13, 1), false);
        assert_eq!(intents.len(), usize::from(action == "volume_up"));
        assert!(app.handle(button(13, 0), false).is_empty());
        assert_eq!(app.nav.page, Page::Home);
    }
}

#[test]
fn an_unassigned_wide_key_hold_leaves_a_folder_without_a_fallback_home() {
    for extra in [false, true] {
        let mut app = folder_app();
        app.extra_inputs = extra;
        let profile = &mut app.cfg["profiles"]["items"][0];
        profile["assignments"]["btn:11"] = json!("none");
        profile["home_pages"][0][0]["pages"][0][0] = json!("");
        app.press(0, Duration::ZERO);
        assert_eq!(app.nav.folder_path, [(0, 0)]);
        // The page has no Up, Home or paging: the wide key's long press is its exit.
        assert_eq!(app.fallback_home(), None);
        assert!(app.clock_visible());
        app.press(13, LONG);
        assert!(app.nav.folder_path.is_empty());
        app.press(0, Duration::ZERO);
        app.cfg["profiles"]["items"][0]["assignments"]["btn:13"] = json!("none");
        assert_eq!(
            app.fallback_home(),
            Some(9),
            "covering the wide key brings back the fallback"
        );
        assert!(!app.clock_visible());
    }
}

#[test]
fn model_fallback_is_visible_local_and_only_for_unreachable_pages() {
    let mut app = folder_app();
    let profile = &mut app.cfg["profiles"]["items"][0];
    profile["assignments"]["btn:11"] = json!("none");
    profile["assignments"]["btn:13"] = json!("none");
    profile["physical"]["knob:0:press"] = json!("home");
    let saved = app.cfg.clone();
    app.press(0, Duration::ZERO);
    app.extra_inputs = true;
    assert_eq!(app.fallback_home(), None);
    app.extra_inputs = false;
    assert_eq!(render(&app, 0).0[&9].sub, "Home");
    assert!(render(&app, 0).0[&11].title.is_empty());
    for action in [1, 0] {
        assert!(app.handle(button(9, action), false).is_empty());
    }
    assert!(app.nav.folder_path.is_empty());
    assert_eq!(app.cfg, saved);
    let pages = &mut app.cfg["profiles"]["items"][0]["home_pages"][0][0]["pages"];
    pages[0][1] = json!("page_next");
    pages
        .as_array_mut()
        .unwrap()
        .push(json!(["up", "", "", "", "", "", "", "", "", ""]));
    app.press(0, Duration::ZERO);
    assert_eq!(app.fallback_home(), None);
}

#[test]
fn feature_screens_own_all_display_keys_without_changing_the_profile() {
    let mut app = folder_app();
    let profile = &mut app.cfg["profiles"]["items"][0];
    profile["home_pages"][0][8] = json!("up");
    for i in 0..14 {
        profile["assignments"][format!("btn:{i}")] = match i {
            7 | 8 => json!("none"),
            10..=12 => json!({"type":"app","name":"Example","path":"/Applications/Example.app"}),
            _ => json!("volume_up"),
        };
    }
    let saved = app.cfg.clone();
    let home = render(&app, 0);
    for page in Page::ALL.into_iter().filter(|p| *p != Page::Home) {
        app.go(page);
        let mut expected = crate::presentation::layout::page(&app, chrono::DateTime::UNIX_EPOCH);
        crate::locale::render(&mut expected.0, &mut expected.1, app.en());
        assert_eq!(render(&app, 0), expected, "{page:?}");
        for i in 0..14 {
            assert!(app.display_binding(i).is_none(), "{page:?} key {i}");
        }
    }
    app.go(Page::Home);
    assert_eq!(app.cfg, saved);
    assert_eq!(render(&app, 0), home);
    assert!(matches!(
        app.handle(button(11, 1), false).as_slice(),
        [Intent::LaunchApp(_)]
    ));
}

#[test]
fn market_retains_view_switching_and_has_an_escape() {
    let mut app = folder_app();
    app.cfg["market"]["enabled"] = json!(true);
    app.press(0, Duration::ZERO);
    app.press(0, Duration::ZERO);
    assert_eq!(app.fallback_home(), None);
    assert!(!app.clock_visible());
    populate_market(&mut app);
    for index in 0..10 {
        app.handle(button(index, 1), false);
        assert!(matches!(
            app.handle(button(index, 0), false).as_slice(),
            [Intent::OpenHeatTab]
        ));
    }
    app.handle(button(11, 1), false);
    assert!(matches!(
        app.handle(button(11, 0), false).as_slice(),
        [Intent::Refresh(Feed::Market(1))]
    ));
    assert!(matches!(
        app.press(13, LONG - Duration::from_millis(1)).as_slice(),
        [Intent::Refresh(Feed::Market(2))]
    ));
    assert_eq!(app.nav.page, Page::Stocks);
    app.handle(button(13, 1), false);
    assert!(app.presses.pressed.contains_key(&13));
    app.presses.pressed.insert(13, Instant::now() - LONG);
    assert!(app.handle(button(13, 0), false).is_empty());
    assert_eq!(app.nav.view, 2);
    assert_eq!(app.nav.page, Page::Home);
    assert_eq!(app.nav.folder_path, [(0, 0)]);
    app.cfg["profiles"]["items"][0]["assignments"]["btn:13"] = json!("volume_up");
    app.go(Page::Stocks);
    assert_eq!(app.fallback_home(), None);
    assert!(app.handle(button(13, 1), false).is_empty());
    assert!(matches!(
        app.handle(button(13, 0), false).as_slice(),
        [Intent::Refresh(Feed::Market(3))]
    ));
    app.press(13, LONG);
    assert!(matches!(
        app.handle(button(13, 1), false).as_slice(),
        [Intent::System(controls::Job::Volume(1))]
    ));
}

#[test]
fn stock_wide_taps_cycle_once_on_release_and_ignore_notifications() {
    let mut app = App::new(json!({}));
    app.cfg["market"]["enabled"] = json!(true);
    app.go(Page::Stocks);
    for view in 0..market::VIEWS.len() {
        assert!(app.handle(button(13, 1), false).is_empty());
        assert_eq!(app.nav.view, view);
        let next = (view + 1) % market::VIEWS.len();
        assert!(matches!(
            app.handle(button(13, 0), false).as_slice(),
            [Intent::Refresh(Feed::Market(v))] if *v == next
        ));
        assert_eq!(app.nav.view, next);
    }
    for during_press in [true, false] {
        if !during_press {
            app.message("Busy", vec![], 10);
        }
        app.handle(button(13, 1), false);
        if during_press {
            app.message("Busy", vec![], 10);
        }
        app.toast = None;
        assert!(app.handle(button(13, 0), false).is_empty());
        assert_eq!((app.nav.page, app.nav.view), (Page::Stocks, 0));
    }
}

#[test]
fn stocks_need_an_exit_when_paging_is_off_but_keep_a_configured_home_knob() {
    let mut app = App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[{
        "id":"A","physical":{"phys:0":"page_prev","phys:1":"page_next","knob:2:press":"home"}
    }]}}));
    app.cfg["market"]["enabled"] = json!(true);
    app.go(Page::Stocks);
    app.set_extra_inputs(true);
    assert_eq!(app.fallback_home(), None);
    for i in [15, 16] {
        for action in [1, 0] {
            assert!(app.handle(button(i, action), true).is_empty());
            assert_eq!(app.nav.page, Page::Stocks);
        }
    }
    app.handle(
        Event {
            index: 19,
            action: 1,
            encoder: true,
        },
        true,
    );
    assert_eq!(app.nav.page, Page::Home);

    app.set_extra_inputs(false);
    app.go(Page::Stocks);
    assert_eq!(app.fallback_home(), None);
    app.press(13, LONG);
    assert_eq!(app.nav.page, Page::Home);
    app.cfg["profiles"]["items"][0]["assignments"] = json!({"btn:13":"none"});
    app.cfg["profiles"]["items"][0]["home_pages"] =
        json!([["", "", "", "", "", "", "", "", "", "page_next"]]);
    app.go(Page::Stocks);
    assert_eq!(app.fallback_home(), None);
    populate_market(&mut app);
    app.handle(button(9, 1), false);
    assert!(matches!(
        app.handle(button(9, 0), false).as_slice(),
        [Intent::OpenHeatTab]
    ));
    assert_eq!(app.nav.page, Page::Stocks);
    app.cfg["feature_page_switching"] = json!(true);
    assert_eq!(app.fallback_home(), None);
}

#[test]
fn held_key_cannot_trigger_new_profile_or_page() {
    for hardware in [false, true] {
        let mut app = folder_app();
        app.press(0, Duration::ZERO);
        app.handle(button(0, 1), hardware);
        let old = app.cfg.clone();
        if hardware {
            assert!(
                matches!(app.handle(Event {index:17, encoder:true, action:1},true).as_slice(),
                [Intent::Profile(id)] if id == "B")
            );
        }
        app.cfg["profiles"]["active"] = json!("B");
        if hardware {
            app.reset_home();
        } else {
            app.reconcile_view(&old);
        }
        assert!(app.handle(button(0, 0), hardware).is_empty());
        app.handle(button(0, 1), hardware);
        assert!(matches!(
            app.handle(button(0, 0), hardware).as_slice(),
            [Intent::System(controls::Job::Media(17))]
        ));
    }
    let mut app = folder_app();
    app.handle(button(0, 1), false);
    app.cfg["profiles"]["items"][0]["assignments"]["btn:12"] = json!("page:6");
    app.handle(button(12, 1), false);
    assert!(app.handle(button(0, 0), false).is_empty());
}

#[test]
fn disabled_root_folder_is_blank_and_inert() {
    let mut app = folder_app();
    app.cfg["profiles"]["items"][0]["assignments"]["btn:0"] = json!("none");
    assert_eq!(render(&app, 0).0[&0], deck::Tile::default());
    for action in [1, 0] {
        assert!(app.handle(button(0, action), false).is_empty());
    }
    assert!(app.nav.folder_path.is_empty());
}

#[test]
fn folder_sync_tracks_identity_across_saves_and_falls_back_one_level() {
    let blank = json!(vec![""; 10]);
    let mut home = json!([blank, blank]);
    home[0][0] = json!({"name":"개발","pages":[blank,blank]});
    home[0][0]["pages"][1][4] =
        json!({"name":"프론트엔드","restoreId":"child","pages":[blank,blank]});
    let mut app = App::new(
        json!({"ui_lang":"en","profiles":{"active":"A","items":[{"id":"A","home_pages":home}]}}),
    );
    for slot in [0, 12, 4, 12] {
        app.press(slot, Duration::ZERO);
    }
    let save = |app: &mut App, pages: &Value| {
        let previous = app.cfg.clone();
        app.cfg["profiles"]["items"][0]["home_pages"] = pages.clone();
        app.apply_config(&previous);
    };
    // Legacy parent moves and its former address remains occupied.
    home[1][3] = home[0][0].take();
    home[0][0] = json!({"name":"other","pages":[blank]});
    home[1][3]["pages"][1][4]["name"] = json!("머신");
    save(&mut app, &home);
    assert_eq!(app.nav.folder_path, [(1, 3), (1, 4)]);
    assert_eq!(app.nav.layout_page, 1);
    app.go(Page::Summary);
    home[1][3]["pages"][1][4]["restoreId"] = json!("replacement");
    save(&mut app, &home);
    assert_eq!(app.nav.folder_path, [(1, 3)]);
    assert_eq!((app.nav.page, app.nav.layout_page), (Page::Home, 1));
    assert_eq!(render(&app, 0).0[&4].title, "머신");
    home[1][3] = json!("");
    save(&mut app, &home);
    assert!(app.nav.folder_path.is_empty());
    assert_eq!((app.nav.page, app.nav.layout_page), (Page::Home, 0));
}

#[test]
fn navigation_all_display_keys_physical_buttons_and_knob_presses() {
    for action in ["page_prev", "page_next", "up", "home"] {
        for index in (0..14).chain(15..20) {
            let blank = json!(vec![""; 10]);
            let mut pages = json!([blank, blank]);
            pages[1][0] = json!({"name":"parent","pages":[blank,blank]});
            pages[1][0]["pages"][1][0] = json!({"name":"child","pages":[blank,blank,blank]});
            let mut profile = json!({"id":"A","home_pages":pages,"assignments":{},"physical":{}});
            match index {
                0..=9 => {
                    profile["home_pages"][1][0]["pages"][1][0]["pages"][0][index as usize] =
                        json!(action)
                }
                10..=13 => profile["assignments"][format!("btn:{index}")] = json!(action),
                15..=16 => profile["physical"][format!("phys:{}", index - 15)] = json!(action),
                _ => profile["physical"][format!("knob:{}:press", index - 17)] = json!(action),
            }
            let mut app =
                App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[profile]}}));
            for _ in 0..2 {
                app.step_page(1);
                app.press(0, Duration::ZERO);
            }
            let tap = |app: &mut App| {
                for action in [1, 0] {
                    app.handle(
                        Event {
                            index,
                            encoder: index >= 17,
                            action,
                        },
                        true,
                    );
                }
            };
            if index < 14 {
                assert_eq!(
                    render(&app, 1700000000).0[&index].sub,
                    controls::navigation(action, false).unwrap().sub
                );
            }
            if action == "up" && index >= 15 {
                app.go(Page::Summary);
                tap(&mut app);
                assert_eq!(
                    (app.nav.page, app.nav.folder_path.len(), app.nav.layout_page),
                    (Page::Home, 2, 0)
                );
            }
            tap(&mut app);
            let expected = match action {
                "page_prev" => (2, 0),
                "page_next" => (2, 1),
                "up" => (1, 1),
                _ => (0, 0),
            };
            assert_eq!(
                (app.nav.folder_path.len(), app.nav.layout_page),
                expected,
                "{index} {action}"
            );
        }
    }
}

#[test]
fn navigation_bottom_keys_accept_apps_in_place_of_paging() {
    for index in [10, 12] {
        let key = json!({"type":"app","name":"Example","path":"/Applications/Example.app","icon":"","fallback":true});
        let mut app = App::new(
            json!({"profiles":{"active":"A","items":[{"id":"A","assignments":{format!("btn:{index}"):key}}]}}),
        );
        assert_eq!(render(&app, 1700000000).0[&index].title, "Example");
        assert!(
            matches!(app.handle(Event{index,action:1,encoder:false},false).as_slice(),[Intent::LaunchApp(path)] if path == "/Applications/Example.app")
        );
        assert!(app
            .handle(
                Event {
                    index,
                    action: 0,
                    encoder: false
                },
                false
            )
            .is_empty());
    }
}

#[test]
fn quick_setup_folder_keys_render_and_dispatch() {
    let blank = json!(vec![""; 10]);
    let mut pages = json!([blank]);
    pages[0][0] = json!({"name":"미디어","pages":[[
        "media_previous","media_play_pause","media_next",
        {"type":"app","path":"/Applications/Chosen.app","name":"Chosen"},
        "summary","agents","machines","stocks","media_mute","up"
    ]]});
    let mut app = App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[
        {"id":"A","home_pages":pages}
    ]}}));
    app.press(0, Duration::ZERO);
    let tiles = render(&app, 1700000000).0;
    for (i, label, code) in [
        (0, "이전 곡", 18),
        (1, "재생/일시정지", 16),
        (2, "다음 곡", 17),
        (8, "소리 끄기", 7),
    ] {
        // The name small at the top and a symbol, with no MEDIA caption.
        assert_eq!(tiles[&i].header, label);
        assert!(tiles[&i].title.is_empty());
        assert!(tiles[&i].symbol.is_some(), "{label} draws its symbol");
        assert!(matches!(app.press(i,Duration::ZERO).as_slice(),
            [Intent::System(controls::Job::Media(k))] if *k == code));
    }
    assert!(matches!(app.press(3,Duration::ZERO).as_slice(),
        [Intent::LaunchApp(path)] if path == "/Applications/Chosen.app"));
    for (i, page) in [(4, Page::Summary), (6, Page::Machines), (7, Page::Stocks)] {
        app.press(i, Duration::ZERO);
        assert_eq!(app.nav.page, page);
        app.navigate(Action::Up);
    }
    // 저장된 설정에 남은 작업 현황 칸은 빈 칸처럼 그리고 눌러도 아무 일이 없다.
    let tiles = render(&app, 1700000000).0;
    assert_eq!(tiles[&5], deck::Tile::default());
    let before = app.nav.folder_path.clone();
    assert!(app.press(5, Duration::ZERO).is_empty());
    assert_eq!((app.nav.page, &app.nav.folder_path), (Page::Home, &before));
}

#[test]
fn folder_keys_render_and_dispatch_only_the_selected_profile() {
    let blank = json!(vec![""; 10]);
    let mut pages = json!([blank, blank]);
    pages[1][2] = json!({"name":"개발","pages":[blank]});
    pages[1][2]["pages"][0][2] = json!({"name":"프론트엔드","pages":[blank]});
    pages[1][2]["pages"][0][2]["pages"][0][2] = json!("machines");
    let mut app = App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[
        {"id":"A","home_pages":pages,"assignments":{"btn:2":"page:3"}},
        {"id":"B","home_pages":[blank]}
    ]}}));
    app.step_page(1);
    for title in ["개발", "프론트엔드", "머신"] {
        assert_eq!(render(&app, 1700000000).0[&2].title, title);
        for action in [1, 0] {
            app.handle(
                Event {
                    index: 2,
                    encoder: false,
                    action,
                },
                false,
            );
        }
    }
    assert_eq!(app.nav.page, Page::Machines);
    let previous = app.cfg.clone();
    app.cfg["profiles"]["active"] = json!("B");
    app.apply_config(&previous);
    assert_eq!((app.nav.page, app.nav.layout_page), (Page::Home, 0));
    assert!(app.nav.folder_path.is_empty());
    assert!(render(&app, 1700000000)
        .0
        .get(&2)
        .is_none_or(|tile| tile.title.is_empty()));
}

#[test]
fn summary_detail_respects_feature_switching_for_display_and_physical_keys() {
    for extra in [false, true] {
        let mut app = folder_app();
        app.cfg["feature_page_switching"] = json!(false);
        let profile = &mut app.cfg["profiles"]["items"][0];
        profile["physical"] = json!({"phys:0":"page_next","knob:0:press":"page_prev"});
        profile["home_pages"][0][0] = json!("summary");
        app.data.llms = limits::fixtures(&json!({"claude":{}, "codex":{}}));
        let tap = |app: &mut App, index| {
            for action in [1, 0] {
                let event = Event {
                    index,
                    action,
                    encoder: index == 17,
                };
                assert!(app.handle(event, extra).is_empty());
            }
        };
        tap(&mut app, 0);
        for (slot, id) in [(0, ProviderId::CLAUDE), (1, ProviderId::CODEX)] {
            assert_eq!(app.nav.page, Page::Summary);
            tap(&mut app, slot);
            let tiles = render(&app, 0).0;
            for index in [12, 10, 15, 17] {
                if !extra && index >= 15 {
                    continue;
                }
                tap(&mut app, index);
                assert_eq!(
                    (app.nav.page, app.nav.limit_focus),
                    (Page::Limits, Some(id))
                );
                if index < 14 {
                    assert_eq!(tiles[&index], deck::Tile::default());
                }
            }
            assert_eq!(tiles[&4].sub, "Summary");
            tap(&mut app, 4);
        }
        tap(&mut app, 0);
        app.sync_view(true, 1);
        let before = app.view().unwrap().view_id.clone();
        let previous = app.cfg.clone();
        app.cfg["feature_page_switching"] = json!(true);
        app.apply_config(&previous);
        app.sync_view(true, 2);
        assert_ne!(app.view().unwrap().view_id, before);
        let tiles = render(&app, 0).0;
        assert_eq!(tiles[&10].title, "◀");
        assert_eq!(tiles[&12].title, "▶");
        tap(&mut app, 10);
        assert_eq!(app.nav.page, Page::Summary);
        tap(&mut app, 1);
        tap(&mut app, 12);
        assert_eq!(app.nav.page, Page::Machines);
    }
}

#[test]
fn summary_opens_a_service_and_detail_follows_it_across_refreshes() {
    let mut app = App::new(json!({"ui_lang":"ko"}));
    let now = 1_800_000_000;
    app.data.llms = limits::fixtures(&json!({
        "claude":{"rate_limits":{"five_hour":{"used_percentage":20,"resets_at":now+3600}}},
        "codex":{"primary":{"used_percent":70,"resets_at":now+86400}},
        "agy":{}
    }));
    assert_eq!(app.shortcuts()[1], "machines");
    for i in [0, 1] {
        for action in [1, 0] {
            assert!(app.handle(button(i, action), false).is_empty());
        }
    }
    assert_eq!(app.nav.page, Page::Limits);
    let (tiles, wide) = render(&app, now);
    assert_eq!(wide.0[0].0, "CODEX · 한도");
    assert_eq!(wide.0[3].0, "정보 없음");
    assert_eq!(wide.0[5].0, "30%");
    assert_eq!(wide.0[6].0, "리셋 1d0h");
    assert!(tiles[&1].border.is_some() && tiles[&6].border.is_some());
    assert!(tiles[&0].border.is_none());
    app.press(5, Duration::ZERO);
    let (_, wide) = render(&app, now);
    assert_eq!(wide.0[0].0, "CLAUDE · 한도");
    assert_eq!(wide.0[2].0, "80%");
    assert_eq!(wide.0[3].0, "리셋 1h00m");
    app.press(2, Duration::ZERO);
    app.data.llms.remove(1);
    let (tiles, wide) = render(&app, now);
    assert_eq!(wide.0[0].0, "AGY · 한도");
    assert!(tiles[&1].border.is_some());
    assert!(tiles[&2].border.is_none());
    app.press(4, Duration::ZERO);
    assert_eq!((app.nav.page, app.nav.limit_focus), (Page::Summary, None));
    app.press(2, Duration::ZERO);
    assert_eq!(app.nav.page, Page::Summary, "empty column");
    app.press(6, Duration::ZERO);
    assert_eq!(app.nav.limit_focus, Some(ProviderId::AGY));
    app.handle(button(4, 1), false);
    app.handle(button(4, 0), false);
    assert_eq!(app.nav.page, Page::Summary);
    assert!(app.step_page(1).is_empty());
    assert_eq!(app.nav.page, Page::Summary);
}

#[test]
fn summary_uses_spare_columns_for_extra_services_and_keeps_detail_reachable() {
    let mut app = App::new(json!({"ui_lang":"ko"}));
    app.go(Page::Summary);
    let services = || {
        vec![
            Fake::new("claude", "CLAUDE"),
            Fake::new("codex", "CODEX"),
            Fake::new("agy", "AGY"),
        ]
    };
    app.data.llms = limits::fake::collect(services());
    assert_eq!(render(&app, 0).0[&8], deck::Tile::default());
    let mut extra = vec![];
    for (col, id, name) in [(3, "kimi", "KIMI"), (4, "opencode", "OPENCODE")] {
        extra.push(Fake::new(id, name));
        let mut all = services();
        all.extend(extra.iter().map(|f| Fake::new(f.id_str(), f.name())));
        app.data.llms = limits::fake::collect(all);
        let (tiles, _) = render(&app, 0);
        assert_eq!(tiles[&col].header, name);
        assert_eq!(tiles[&(5 + col)].header, format!("{name} 페이스"));
        for slot in [col, col + 5] {
            app.press(slot, Duration::ZERO);
            assert_eq!(
                (app.nav.page, app.nav.limit_focus),
                (Page::Limits, Some(ProviderId::new(id)))
            );
            let (detail, _) = render(&app, 0);
            assert_eq!(detail[&col].header, format!("{name} 5H"));
            assert_eq!(detail[&(5 + col)].header, format!("{name} 주간"));
            assert!(detail[&col].border.is_some());
            app.press(if col == 4 { 10 } else { 4 }, Duration::ZERO);
            assert_eq!(app.nav.page, Page::Summary);
        }
    }
}

#[test]
fn limit_detail_preserves_folder_and_legacy_shortcuts() {
    let mut app = folder_app();
    app.cfg["profiles"]["items"][0]["home_pages"][0][0]["pages"][0] =
        json!(["summary", "limits", "", "", "", "", "", "", "", "up"]);
    app.data.llms = limits::fixtures(&json!({}));
    app.data.llms[0].login = true;
    app.press(0, Duration::ZERO);
    app.press(0, Duration::ZERO);
    assert!(matches!(
        app.press(0, LONG).as_slice(),
        [Intent::Login(ProviderId::CLAUDE)]
    ));
    assert_eq!(app.nav.page, Page::Summary);
    app.press(0, Duration::ZERO);
    assert_eq!(app.nav.page, Page::Limits);
    assert!(matches!(
        app.press(5, LONG).as_slice(),
        [Intent::Login(ProviderId::CLAUDE)]
    ));
    let (_, wide) = render(&app, 0);
    assert_eq!(wide.0[0].0, "CLAUDE · Limits");
    // 기능 화면의 뒤로 키와 시계 길게 누르기로 원래 폴더까지 돌아온다.
    for index in [10, 12] {
        app.handle(button(index, 1), false);
        app.handle(button(index, 0), false);
        assert_eq!(app.nav.page, Page::Limits);
        assert_eq!(app.nav.folder_path, [(0, 0)]);
    }
    app.handle(button(4, 1), false);
    app.handle(button(4, 0), false);
    assert_eq!(app.nav.page, Page::Summary);
    app.press(13, LONG);
    assert_eq!(app.nav.page, Page::Home);
    assert_eq!(app.nav.folder_path, [(0, 0)]);
    app.press(1, Duration::ZERO);
    assert_eq!((app.nav.page, app.nav.limit_focus), (Page::Limits, None));
    for index in [10, 12] {
        assert_eq!(render(&app, 0).0[&index], deck::Tile::default());
        app.press(index, Duration::ZERO);
        assert_eq!(app.nav.page, Page::Limits);
    }
    app.navigate(Action::Up);
    assert_eq!(app.nav.page, Page::Home);
    app.press(0, Duration::ZERO);
    app.press(0, Duration::ZERO);
    app.press(11, Duration::ZERO);
    assert_eq!((app.nav.page, app.nav.limit_focus), (Page::Home, None));
    assert!(app.nav.folder_path.is_empty());
}

#[test]
fn home_layout_moves_tiles_and_presses() {
    let mut app = App::new(json!({"ui_lang":"ko"}));
    let (tiles, _) = render(&app, 1700000000);
    assert_eq!(tiles[&0].title, "요약");
    assert_eq!(tiles[&1].title, "머신");
    assert_eq!(tiles[&2].title, "주식");
    for (i, page) in [(0, Page::Summary), (1, Page::Machines), (2, Page::Stocks)] {
        app.press(i, Duration::ZERO);
        assert_eq!(app.nav.page, page);
        app.go(Page::Home);
    }
    app.cfg["home_layout"] = json!(["stocks", "", "summary", "nope"]);
    let (tiles, _) = render(&app, 1700000000);
    assert_eq!(tiles[&0].title, "주식");
    assert_eq!(tiles[&2].title, "요약");
    assert!(!tiles.contains_key(&1) || tiles[&1].title.is_empty());
    assert!(!tiles.contains_key(&5) || tiles[&5].title.is_empty());
    app.press(0, Duration::ZERO);
    assert_eq!(app.nav.page, Page::Stocks);
    app.go(Page::Home);
    app.press(2, Duration::ZERO);
    assert_eq!(app.nav.page, Page::Summary);
    app.go(Page::Home);
    app.press(3, Duration::ZERO); // 모르는 이름 = 빈 칸: 그대로 홈
    assert_eq!(app.nav.page, Page::Home);
}

#[test]
fn page_six_tile_actions_and_center_wrap() {
    let mut app = App::new(json!({"ui_lang":"ko","market":{"enabled":true}}));
    assert!(matches!(
        app.go(Page::Stocks).as_slice(),
        [Intent::Refresh(Feed::Market(0))]
    ));
    for view in 0..6 {
        populate_market(&mut app);
        for i in 0..10 {
            assert!(matches!(
                app.press(i, Duration::ZERO).as_slice(),
                [Intent::OpenHeatTab]
            ));
        }
        let (tiles, _) = render(&app, 1700000000);
        assert_eq!(
            tiles[&11].sub,
            format!("→ {}", market::VIEWS[(view + 1) % 6].label())
        );
        assert!(
            matches!(app.press(11,Duration::ZERO).as_slice(),[Intent::Refresh(Feed::Market(v))] if *v==(view+1)%6)
        );
    }
    assert!(matches!(
        app.press(11, LONG).as_slice(),
        [Intent::Brightness(3)]
    ));
    assert_eq!(app.nav.view, 0);
}

#[test]
fn legacy_display_actions_are_home_only_but_hardware_bindings_remain_active() {
    let mut app = App::new(json!({"ui_lang":"ko","input_actions":{
        "btn:11":"volume_up","btn:0":"none","knob:1:left":"brightness_down","phys:1":"media_play_pause"
    }}));
    app.cfg["market"]["enabled"] = json!(true);
    app.go(Page::Stocks);
    let ev = |index, encoder, action| Event {
        index,
        encoder,
        action,
    };
    assert!(app.handle(ev(11, false, 1), false).is_empty());
    assert!(matches!(
        app.handle(ev(11, false, 0), false).as_slice(),
        [Intent::Refresh(Feed::Market(1))]
    ));
    populate_market(&mut app);
    assert!(app.handle(ev(0, false, 1), false).is_empty());
    assert!(matches!(
        app.handle(ev(0, false, 0), false).as_slice(),
        [Intent::OpenHeatTab]
    ));
    assert_eq!(app.nav.view, 1);
    assert!(matches!(
        app.handle(ev(18, true, 2), true).as_slice(),
        [Intent::System(controls::Job::Brightness(-1))]
    ));
    assert!(matches!(
        app.handle(ev(16, false, 1), true).as_slice(),
        [Intent::System(controls::Job::Media(16))]
    ));
    assert!(app.handle(ev(16, false, 0), true).is_empty());
}

#[test]
fn cleanup_requires_two_matching_long_presses() {
    let mut app = App::new(
        json!({"ui_lang":"ko","machines":[{"name":"Local","mole":true},{"name":"Remote","ssh":"test-mac","mole":true}]}),
    );
    app.go(Page::Machines);
    app.press(1, Duration::ZERO);
    assert_eq!(app.nav.page, Page::MachineDetail);
    assert_eq!(app.nav.device_idx, 1);
    for i in 7..=9 {
        assert!(app.press(i, Duration::ZERO).is_empty());
        assert!(app.press(i, LONG).is_empty());
        assert!(matches!(app.press(i,LONG).as_slice(),
            [Intent::Cleanup(m,a)] if m.ssh.as_deref()==Some("test-mac") && *a==machines::Action::ALL[(i-7) as usize]));
    }
    app.press(7, LONG);
    assert!(app.press(8, LONG).is_empty());
    app.dev_armed.as_mut().unwrap().2 = Instant::now() - ARM;
    assert!(app.press(8, LONG).is_empty());
}

#[test]
fn release_only_reports_still_press_once() {
    let mut app = App::new(json!({"ui_lang":"ko"}));
    // 눌림 없이 해제만 오는 기기도 짧게 누른 것으로 본다.
    app.handle(button(0, 0), false);
    assert_eq!(app.nav.page, Page::Summary);
    app.handle(button(11, 0), false);
    assert_eq!(app.nav.page, Page::Home);
    // 이전·다음은 해제만으로는 움직이지 않는다.
    app.go(Page::Summary);
    assert!(app.handle(button(12, 0), false).is_empty());
    assert_eq!(app.nav.page, Page::Summary);
}

#[test]
fn long_press_starts_at_exactly_800ms() {
    let short = LONG - Duration::from_millis(1);
    assert_eq!(LONG, Duration::from_millis(800));
    assert_eq!(ARM, Duration::from_secs(10));
    let mut app = App::new(json!({"ui_lang":"ko"}));
    app.go(Page::Summary);
    assert!(matches!(
        app.press(11, LONG).as_slice(),
        [Intent::Brightness(_)]
    ));
    assert_eq!(app.nav.page, Page::Summary);
    assert!(!matches!(
        app.press(11, short).as_slice(),
        [Intent::Brightness(_)]
    ));
    assert_eq!(app.nav.page, Page::Home);
    app.go(Page::Summary);
    app.data.llms = limits::fixtures(&json!({}));
    app.data.llms[0].login = true;
    app.press(0, short);
    assert_eq!(
        (app.nav.page, app.nav.limit_focus),
        (Page::Limits, Some(ProviderId::CLAUDE))
    );
    assert!(matches!(
        app.press(0, LONG).as_slice(),
        [Intent::Login(ProviderId::CLAUDE)]
    ));
}

#[test]
fn feature_switching_is_opt_in_and_keeps_the_launching_folder() {
    let mut app = folder_app();
    app.cfg["market"]["enabled"] = json!(true);
    let profile = &mut app.cfg["profiles"]["items"][0];
    profile["assignments"] = json!({});
    profile["home_pages"][0][0]["pages"] = json!([
        ["", "", "", "", "", "", "", "", "", ""],
        ["summary", "", "", "", "", "", "", "", "", "up"]
    ]);
    let tap = |app: &mut App, i| {
        let intents = app.handle(button(i, 1), false);
        assert!(app.handle(button(i, 0), false).is_empty());
        intents
    };
    tap(&mut app, 0);
    tap(&mut app, 12);
    assert_eq!(app.nav.layout_page, 1);
    tap(&mut app, 0);
    assert_eq!(app.nav.page, Page::Summary);
    for page in [Page::Summary, Page::Machines] {
        app.go(page);
        for i in [10, 12] {
            assert_eq!(render(&app, 0).0[&i], deck::Tile::default());
            assert!(tap(&mut app, i).is_empty());
            assert_eq!((app.nav.page, app.nav.layout_page), (page, 1));
        }
    }
    app.go(Page::Stocks);
    for (index, view) in [(10, 5), (12, 0)] {
        assert!(
            matches!(tap(&mut app,index).as_slice(),[Intent::Refresh(Feed::Market(v))] if *v == view)
        );
        assert_eq!((app.nav.page, app.nav.layout_page), (Page::Stocks, 1));
        assert_eq!(app.nav.folder_path, [(0, 0)]);
    }
    app.cfg["feature_page_switching"] = json!(true);
    assert_eq!(render(&app, 0).0[&12].title, "▶");
    tap(&mut app, 12);
    assert_eq!(app.nav.page, Page::Summary);
    tap(&mut app, 12);
    assert_eq!(app.nav.page, Page::Machines);
    assert!(matches!(
        tap(&mut app, 12).as_slice(),
        [Intent::Refresh(Feed::Market(0))]
    ));
    assert_eq!(app.nav.page, Page::Stocks);
    tap(&mut app, 10);
    assert_eq!(app.nav.page, Page::Machines);
    app.press(13, LONG);
    assert_eq!((app.nav.page, app.nav.layout_page), (Page::Home, 1));
    assert_eq!(app.nav.folder_path, [(0, 0)]);
    tap(&mut app, 10);
    assert_eq!(app.nav.layout_page, 0);
}

#[test]
fn feature_switching_covers_physical_inputs_and_ignores_home_overrides() {
    let mut app = folder_app();
    let profile = &mut app.cfg["profiles"]["items"][0];
    profile["home_pages"][0][1] = json!("page_next");
    profile["assignments"]["btn:10"] = json!("page_prev");
    profile["physical"]["phys:0"] = json!("page_next");
    profile["physical"]["knob:0:press"] = json!("page_prev");
    app.cfg["feature_page_switching"] = json!(false);
    app.go(Page::Machines);
    for index in [10, 12, 15, 17] {
        if index < 14 {
            assert_eq!(render(&app, 0).0[&index], deck::Tile::default());
        }
        for action in [1, 0] {
            assert!(app
                .handle(
                    Event {
                        index,
                        action,
                        encoder: index == 17
                    },
                    true
                )
                .is_empty());
            assert_eq!(app.nav.page, Page::Machines);
        }
    }
    app.cfg["feature_page_switching"] = json!(true);
    app.handle(button(15, 1), true);
    assert_eq!(app.nav.page, Page::Stocks);
}

#[test]
fn page_table_pins_previous_next_and_up_for_every_page() {
    // (페이지, 요약에서 연 상세인지, 이전, 다음, 상위)
    let table = [
        (Page::Home, false, Page::Stocks, Page::Summary, Page::Home),
        (
            Page::Summary,
            false,
            Page::Stocks,
            Page::Machines,
            Page::Home,
        ),
        (
            Page::Limits,
            false,
            Page::Summary,
            Page::Machines,
            Page::Home,
        ),
        (
            Page::Limits,
            true,
            Page::Summary,
            Page::Machines,
            Page::Summary,
        ),
        (
            Page::Machines,
            false,
            Page::Summary,
            Page::Stocks,
            Page::Home,
        ),
        (
            Page::Stocks,
            false,
            Page::Machines,
            Page::Summary,
            Page::Home,
        ),
        (
            Page::MachineDetail,
            false,
            Page::Stocks,
            Page::Summary,
            Page::Machines,
        ),
    ];
    for (page, focused, prev, next, up) in table {
        let open = || {
            let mut app = App::new(json!({"ui_lang":"ko","feature_page_switching":true}));
            app.go(page);
            if focused {
                app.nav.limit_focus = Some(ProviderId::CLAUDE);
            }
            app
        };
        let mut app = open();
        app.navigate(Action::Next(-1));
        assert_eq!(app.nav.page, prev, "prev from {page:?} {focused}");
        let mut app = open();
        app.navigate(Action::Next(1));
        assert_eq!(app.nav.page, next, "next from {page:?} {focused}");
        let mut app = open();
        app.navigate(Action::Up);
        assert_eq!(app.nav.page, up, "up from {page:?} {focused}");
    }
}

#[test]
fn machine_detail_center_key_says_home_in_both_languages() {
    for (lang, header, title, sub) in [
        ("ko", "기기", "홈", "길게: 밝기 80"),
        ("en", "Mac", "Home", "Hold: bright 80"),
    ] {
        let mut app = App::new(json!({"ui_lang":lang,"machines":[{"name":"Local"}]}));
        app.go(Page::Machines);
        app.press(0, Duration::ZERO);
        assert_eq!(app.nav.page, Page::MachineDetail);
        let tiles = crate::presentation::render(&app, 0).0;
        let key = &tiles[&11];
        assert_eq!(
            (key.header.as_str(), key.title.as_str(), key.sub.as_str()),
            (header, title, sub),
            "{lang}"
        );
        // 표시만 바뀌었다: 짧게 누르면 여전히 홈으로 간다.
        app.press(11, Duration::ZERO);
        assert_eq!(app.nav.page, Page::Home, "{lang}");
    }
}

#[test]
fn page_table_pins_ids_feeds_and_page_count_text() {
    for parcels in [false, true] {
        let total = if parcels { 8 } else { 7 };
        let mut app = App::new(json!({"ui_lang":"ko","parcels":{"enabled":parcels}}));
        app.cfg["market"]["enabled"] = json!(true);
        for (page, feed, header) in [
            (Page::Home, None, format!("0/{total} 페이지")),
            (Page::Summary, None, format!("1/{total} 페이지")),
            (Page::Limits, None, format!("2/{total} 페이지")),
            (Page::Machines, None, format!("4/{total} 페이지")),
            (
                Page::Stocks,
                Some(Feed::Market(0)),
                format!("6/{total} 페이지"),
            ),
            (
                Page::MachineDetail,
                Some(Feed::Machines(Some(0))),
                "기기".to_string(),
            ),
        ] {
            let intents = app.go(page);
            assert_eq!(app.nav.page, page);
            assert_eq!(app.page_feed(), feed, "{page:?}");
            assert_eq!(intents.len(), usize::from(feed.is_some()));
            let tiles = crate::presentation::layout::page(&app, chrono::DateTime::UNIX_EPOCH).0;
            assert_eq!(tiles[&11].header, header, "{page:?}");
            // 가운데 키는 짧게 누르면 홈, 길게 누르면 밝기다. 증시만 보기 전환이다.
            if page != Page::Stocks {
                assert_eq!(tiles[&11].title, "홈", "{page:?}");
                assert!(tiles[&11].sub.starts_with("길게: 밝기 "), "{page:?}");
            }
        }
        // 지원하지 않는 번호는 무시한다.
        // 지원하지 않는 번호는 `page:N` 할당에서 무시한다. 홈의 0번 칸은 원래 요약을 연다.
        app.go(Page::Home);
        // 없앤 작업 현황(3)과 워크트리(16)도 같다.
        for page in [3, 5, 7, 15, 16, 18, 255] {
            assert!(Page::try_from(page).is_err());
            app.cfg["input_actions"] = json!({"btn:0": format!("page:{page}")});
            assert!(app.handle(button(0, 1), false).is_empty());
            app.handle(button(0, 0), false);
            assert_eq!(app.nav.page, Page::Home);
        }
    }
}

#[test]
fn a_late_list_refresh_keeps_the_detail_trash_data() {
    let mut app = App::new(json!({"ui_lang":"ko"}));
    let trash = Some((3, 1.5));
    app.data.machines = vec![
        machines::Machine::sample("A", true, trash),
        machines::Machine::sample("B", true, trash),
    ];
    // 상세(0번) 조회가 끝난 뒤 늦게 온 목록 조회는 휴지통 정보를 지우지 않는다.
    app.receive(Update::Machines(
        None,
        vec![
            machines::Machine::sample("A", true, None),
            machines::Machine::sample("B", false, None),
        ],
    ));
    assert_eq!(app.data.machines[0].trash(), trash);
    assert_eq!(app.data.machines[1].trash(), None, "offline host");
    // 상세 조회 결과는 그 기기의 값을 새로 쓴다.
    app.data.machines[1] = machines::Machine::sample("B", true, trash);
    app.receive(Update::Machines(
        Some(0),
        vec![
            machines::Machine::sample("A", true, None),
            machines::Machine::sample("B", true, None),
        ],
    ));
    assert_eq!(app.data.machines[0].trash(), None);
    assert_eq!(app.data.machines[1].trash(), trash);
}

#[test]
fn missing_detail_and_collector_login_texts_are_pinned() {
    for (lang, missing, collector) in [
        (
            "ko",
            ["CODEX", "한도 정보 없음"],
            ["AGY", "agy 컴퓨터에서", "agy 로그인"],
        ),
        (
            "en",
            ["CODEX", "no data"],
            ["AGY", "On the agy computer", "sign in to agy"],
        ),
    ] {
        let texts =
            |app: &App| -> Vec<String> { render(app, 0).1 .0.into_iter().map(|w| w.0).collect() };
        let mut app = App::new(json!({"ui_lang": lang}));
        app.data.llms = limits::fixtures(&json!({"codex":{}, "agy":{}}));
        app.go(Page::Summary);
        app.press(1, Duration::ZERO);
        // 선택한 서비스가 다음 조회에서 사라져도 상세에 머문다.
        app.data.llms.remove(1);
        assert_eq!(texts(&app), missing);
        app.data.llms[1].login = true;
        app.data.llms[1].collector = true;
        assert!(app.press(1, LONG).is_empty());
        assert_eq!(texts(&app), collector);
    }
}

#[test]
fn three_to_five_services_fill_columns_and_open_their_detail() {
    let now = 1_800_000_000;
    let all = || {
        vec![
            Fake::new("claude", "CLAUDE").with_five(0.8, now + 3600),
            Fake::new("codex", "CODEX").with_five(0.3, now + 7200),
            Fake::new("agy", "AGY"),
            Fake::new("kimi", "KIMI").with_five(0.5, now + 600),
            Fake::new("opencode", "OPENCODE"),
        ]
    };
    let names = ["CLAUDE", "CODEX", "AGY", "KIMI", "OPENCODE"];
    for n in 3..=5 {
        let mut app = App::new(json!({"ui_lang":"ko"}));
        app.go(Page::Summary);
        app.data.llms = limits::fake::collect(all().into_iter().take(n).collect());
        let tiles = render(&app, now).0;
        for (col, name) in names.iter().take(n).enumerate() {
            assert_eq!(tiles[&(col as u8)].header, *name, "{n}");
            assert_eq!(tiles[&(col as u8 + 5)].header, format!("{name} 페이스"));
        }
        let header = |i: u8| tiles.get(&i).map_or("", |t| t.header.as_str());
        // 추천·다음 리셋·갱신 시각은 빈 열에만 나온다.
        match n {
            3 => {
                assert_eq!(
                    (header(3), tiles[&3].title.as_str()),
                    ("지금 쓰기 좋은", "CLAUDE")
                );
                assert_eq!((header(4), tiles[&4].sub.as_str()), ("다음 리셋", "CLAUDE"));
                assert_eq!(header(9), "갱신");
            }
            4 => {
                assert_eq!((header(4), tiles[&4].sub.as_str()), ("다음 리셋", "KIMI"));
                assert_eq!(header(9), "갱신");
            }
            _ => {
                for extra in ["지금 쓰기 좋은", "다음 리셋", "갱신"] {
                    assert!((0..10).all(|i| header(i) != extra), "{extra}");
                }
            }
        }
        // 요약에는 작업 현황이 들어오지 않는다.
        assert!(tiles
            .values()
            .all(|t| !t.header.contains("작업") && !t.title.contains("작업")));
        // 빈 칸은 동작하지 않는다.
        if n < 5 {
            for key in [n as u8, n as u8 + 5] {
                assert!(app.press(key, Duration::ZERO).is_empty());
                assert_eq!(app.nav.page, Page::Summary);
            }
        }
        for (col, name) in names.iter().take(n).enumerate() {
            for slot in [col as u8, col as u8 + 5] {
                app.press(slot, Duration::ZERO);
                let id = app.data.llms[col].id;
                assert_eq!(
                    (app.nav.page, app.nav.limit_focus),
                    (Page::Limits, Some(id))
                );
                let (detail, wide) = render(&app, now);
                assert_eq!(wide.0[0].0, format!("{name} · 한도"));
                assert!(detail[&(col as u8)].border.is_some());
                assert!(detail[&(col as u8 + 5)].border.is_some());
                // 다섯 번째 열까지 차면 뒤로 키가 5번에서 11번으로 옮겨진다.
                let back = if n == 5 { 10 } else { 4 };
                assert_eq!(detail[&back].header, "뒤로");
                assert_eq!(detail[&12], deck::Tile::default());
                app.press(back, Duration::ZERO);
                assert_eq!(app.nav.page, Page::Summary);
                app.press(slot, Duration::ZERO);
                app.navigate(Action::Up);
                assert_eq!((app.nav.page, app.nav.limit_focus), (Page::Summary, None));
            }
        }
    }
    // 조회 순서가 바뀌어도 고른 서비스를 따라간다.
    let mut app = App::new(json!({"ui_lang":"ko"}));
    app.go(Page::Summary);
    app.data.llms = limits::fake::collect(all());
    app.press(2, Duration::ZERO);
    let mut rotated = all();
    rotated.rotate_left(2);
    app.data.llms = limits::fake::collect(rotated);
    let (detail, wide) = render(&app, now);
    assert_eq!(wide.0[0].0, "AGY · 한도");
    assert!(detail[&0].border.is_some() && detail[&5].border.is_some());
    assert!(detail[&2].border.is_none());
}

/// A knob press assigned `action`, in every profile, with `ids` in list order.
fn knob_press_app(ids: &[&str], active: &str, action: &str) -> App {
    let items: Vec<_> = ids
        .iter()
        .map(|id| json!({"id": id, "home_pages": [vec![""; 10]], "physical": {"knob:0:press": action}}))
        .collect();
    App::new(json!({"ui_lang":"en","profiles":{"active":active,"items":items}}))
}

fn knob_press(app: &mut App) -> Vec<Intent> {
    app.handle(
        Event {
            index: 17,
            encoder: true,
            action: 1,
        },
        true,
    )
}

#[test]
fn profile_next_switches_in_list_order_and_wraps_to_the_first() {
    for (active, next) in [("A", "B"), ("B", "C"), ("C", "A"), ("gone", "B")] {
        let mut app = knob_press_app(&["A", "B", "C"], active, "profile_next");
        assert!(
            matches!(knob_press(&mut app).as_slice(), [Intent::Profile(id)] if id == next),
            "{active} -> {next}"
        );
    }
}

#[test]
fn profile_next_with_one_profile_does_nothing() {
    let mut app = knob_press_app(&["A"], "A", "profile_next");
    assert!(knob_press(&mut app).is_empty());
}

#[test]
fn saved_switch_to_one_profile_keys_still_work() {
    let mut app = knob_press_app(&["A", "B", "C"], "A", "profile:C");
    assert!(matches!(knob_press(&mut app).as_slice(), [Intent::Profile(id)] if id == "C"));
    let mut app = knob_press_app(&["A", "B", "C"], "A", "profile:Z");
    assert!(
        knob_press(&mut app).is_empty(),
        "a deleted profile is ignored"
    );
    assert_eq!(
        controls::action("profile_next", true),
        None,
        "never on a knob turn"
    );
    assert_eq!(
        controls::action("profile_next", false),
        Some(controls::Action::ProfileNext)
    );
}

#[test]
fn profile_key_tiles_follow_the_deck_language() {
    for (lang, volume, mute) in [
        ("ko", "음량 올리기", "소리 끄기"),
        ("en", "Volume up", "Mute"),
    ] {
        let app = App::new(
            json!({"ui_lang":lang,"profiles":{"active":"A","items":[{"id":"A",
            "home_pages":[["","","","","","","","","",""]],
            "assignments":{"btn:0":"volume_up","btn:1":"media_mute"}}]}}),
        );
        let tiles = render(&app, 1700000000).0;
        assert_eq!(tiles[&0].title, volume, "{lang}");
        assert_eq!(
            tiles[&0].header,
            if lang == "ko" { "음량" } else { "VOLUME" }
        );
        // A media key: its name small at the top, its symbol below.
        assert_eq!(
            (tiles[&1].header.as_str(), tiles[&1].title.as_str()),
            (mute, ""),
            "{lang}"
        );
        assert_eq!(tiles[&1].symbol, Some(crate::deck::Symbol::Mute));
    }
}

#[test]
fn view_ids_follow_the_location_not_the_picture() {
    let blank = json!(vec![""; 10]);
    let mut inner = blank.clone();
    inner[0] = json!("stocks");
    let mut home = blank.clone();
    // Two folders that draw the same keys inside.
    home[0] = json!({"name":"Dev","pages":[inner.clone()]});
    home[1] = json!({"name":"Media","pages":[inner]});
    let mut app = App::new(json!({"ui_lang":"en","profiles":{"active":"A","items":[
        {"id":"A","home_pages":[home, blank]},
        {"id":"B","home_pages":[["media_next","","","","","","","","",""]]}
    ]}}));
    let id = |app: &App| app.view().unwrap().view_id.clone();

    assert!(app.view().is_none(), "nothing before the first sync");
    app.sync_view(true, 0);
    let root = id(&app);
    app.sync_view(true, 0);
    assert_eq!(id(&app), root, "an unchanged location keeps its id");
    let v = app.view().unwrap();
    assert_eq!(
        (v.profile_id.as_str(), v.page, v.layout_page),
        ("A", Page::Home, 0)
    );
    assert!(v.folder_path.is_empty());
    assert_eq!(
        v.to_json(),
        json!({"profile_id":"A","page":0,"folder_path":[],"layout_page":0,"view_id":root})
    );

    app.press(0, Duration::ZERO);
    app.sync_view(true, 0);
    let dev = id(&app);
    assert_ne!(dev, root);
    assert_eq!(app.view().unwrap().folder_path, [(0, 0)]);
    assert_eq!(
        app.view().unwrap().to_json()["folder_path"],
        json!([[0, 0]])
    );

    app.reset_home();
    app.press(1, Duration::ZERO);
    app.sync_view(true, 0);
    let media = id(&app);
    assert_ne!(media, dev, "same picture, different folder");
    assert_eq!(app.view().unwrap().folder_path, [(0, 1)]);

    app.reset_home();
    app.press(0, Duration::ZERO);
    app.sync_view(true, 0);
    assert_eq!(app.view().unwrap().folder_path, [(0, 0)]);
    assert_ne!(
        id(&app),
        dev,
        "a return is told apart from the earlier visit"
    );

    // The second home page.
    app.reset_home();
    app.step_page(1);
    app.sync_view(true, 0);
    assert_eq!(app.view().unwrap().layout_page, 1);
    let second = id(&app);

    // Config revisions that leave the shown layout alone keep the id.
    app.cfg["device_brightness"] = json!(20);
    app.sync_view(true, 1);
    assert_eq!(id(&app), second);
    // A saved layout change on the same location gets a new one.
    app.cfg["profiles"]["items"][0]["home_pages"][1][0] = json!("summary");
    app.sync_view(true, 2);
    let changed = id(&app);
    assert_ne!(changed, second);
    assert_eq!(app.view().unwrap().layout_page, 1);

    // A model change can change what the deck draws.
    app.set_extra_inputs(true);
    app.sync_view(true, 2);
    assert_ne!(id(&app), changed);

    app.sync_view(false, 2);
    assert!(app.view().is_none(), "no location while disconnected");
    app.sync_view(true, 2);
    let reconnected = id(&app);
    assert_ne!(reconnected, changed);

    let previous = app.cfg.clone();
    app.cfg["profiles"]["active"] = json!("B");
    app.reconcile_view(&previous);
    app.sync_view(true, 3);
    let v = app.view().unwrap();
    assert_eq!(v.profile_id, "B");
    assert!(v.folder_path.is_empty());
    assert_ne!(v.view_id, reconnected);
}

#[test]
fn layout_format_2_runs_slot_actions_like_assignments_and_ignores_keys_1_to_10() {
    let tap = |app: &mut App, index: u8| {
        let mut out = app.handle(button(index, 1), false);
        out.extend(app.handle(button(index, 0), false));
        out
    };
    // The same action as a format-2 layout slot and as a format-1 profile key.
    for (action, check) in [
        (
            "volume_up",
            (|out: &[Intent], _: &App| matches!(out, [Intent::System(controls::Job::Volume(1))]))
                as fn(&[Intent], &App) -> bool,
        ),
        ("media_mute", |out, _| {
            matches!(out, [Intent::System(controls::Job::Media(_))])
        }),
        (
            "profile:B",
            |out, _| matches!(out, [Intent::Profile(id)] if id == "B"),
        ),
        ("page:1", |_, app| app.nav.page != Page::Home),
    ] {
        let mut slot = vec![json!(""); 10];
        slot[4] = json!(action);
        let mut v2 = App::new(
            json!({"layout_format":2,"ui_lang":"en","profiles":{"active":"A","items":[
                {"id":"A","home_pages":[slot],"assignments":{"btn:4":"volume_down"}},
                {"id":"B","home_pages":[vec![""; 10]]}
            ]}}),
        );
        let mut v1 = App::new(json!({"ui_lang":"en","profiles":{"active":"A","items":[
            {"id":"A","home_pages":[vec![""; 10]],"assignments":{"btn:4":action}},
            {"id":"B","home_pages":[vec![""; 10]]}
        ]}}));
        // The tile is drawn as the action, not as the ignored btn:4.
        // Media keys keep the layout's own media tile from format 1; only the label must match.
        let (t2, t1) = (
            render(&v2, 1700000000).0[&4].clone(),
            render(&v1, 1700000000).0[&4].clone(),
        );
        if action.starts_with("media_") {
            assert_eq!(t2.title, t1.title, "{action}");
        } else {
            assert_eq!(t2, t1, "{action}");
        }
        assert!(v2.display_binding(4).is_none());
        let (a, b) = (tap(&mut v2, 4), tap(&mut v1, 4));
        assert!(check(&a, &v2), "{action} v2");
        assert!(check(&b, &v1), "{action} v1");
    }
}

#[test]
fn home_items_are_not_actions() {
    // A home-layout slot runs an action first and a home item otherwise, while the tile is
    // drawn the other way round: the two id sets must not overlap.
    for (id, ..) in HOME_ITEMS {
        assert!(controls::action(id, false).is_none(), "{id}");
    }
}

#[test]
fn layout_format_2_actions_inside_folders_render_and_run_like_on_home() {
    let blank = json!(vec![""; 10]);
    let mut folder_page = blank.clone();
    folder_page[5] = json!("volume_up");
    let mut home = blank.clone();
    home[1] = json!({"name":"미디어","pages":[folder_page]});
    home[6] = json!("volume_up");
    let mut app = App::new(
        json!({"layout_format":2,"ui_lang":"ko","profiles":{"active":"A","items":[
            {"id":"A","home_pages":[home],"assignments":{}}
        ]}}),
    );
    let on_home = render(&app, 1700000000).0[&6].clone();
    let tap = |app: &mut App, index: u8| {
        let mut out = app.handle(button(index, 1), false);
        out.extend(app.handle(button(index, 0), false));
        out
    };
    assert!(tap(&mut app, 1).is_empty(), "opens the folder");
    assert_eq!(app.nav.folder_path.len(), 1);
    assert_eq!(render(&app, 1700000000).0[&5], on_home);
    assert!(matches!(
        tap(&mut app, 5).as_slice(),
        [Intent::System(controls::Job::Volume(1))]
    ));
    assert_eq!(
        app.nav.folder_path.len(),
        1,
        "an action stays in the folder"
    );
}

#[test]
fn layout_format_2_ignores_keys_1_to_10_an_older_version_wrote_back() {
    let blank = json!(vec![""; 10]);
    let mut home = blank.clone();
    home[0] = json!("summary");
    home[1] = json!("volume_up");
    let cfg = |assignments: Value| {
        json!({"layout_format":2,"ui_lang":"ko","profiles":{"active":"A","items":[
            {"id":"A","home_pages":[home.clone()],"assignments":assignments}
        ]}})
    };
    let clean = App::new(cfg(json!({})));
    let mut stale = App::new(cfg(
        json!({"btn:0":"volume_down","btn:1":"none","btn:2":"page:4"}),
    ));
    // Drawn as the layout alone.
    assert_eq!(render(&stale, 1700000000), render(&clean, 1700000000));
    let tap = |app: &mut App, index: u8| {
        let mut out = app.handle(button(index, 1), false);
        out.extend(app.handle(button(index, 0), false));
        out
    };
    // Pressed as the layout: slot 2 runs its own action, slot 3 is empty, slot 1 opens Summary.
    assert!(matches!(
        tap(&mut stale, 1).as_slice(),
        [Intent::System(controls::Job::Volume(1))]
    ));
    assert!(tap(&mut stale, 2).is_empty());
    assert_eq!(stale.nav.page, Page::Home);
    tap(&mut stale, 0);
    assert_eq!(stale.nav.page, Page::Summary);
}

fn populate_market(app: &mut App) {
    app.data.market[app.nav.view].quotes = Some(
        (0..10)
            .map(|i| market::Quote {
                name: format!("row{i}"),
                change: Some(1.),
                ..Default::default()
            })
            .collect(),
    );
}

#[test]
fn market_rotation_remembers_position_and_only_resets_changed_data() {
    let mut app = App::new(
        json!({"ui_lang":"ko","market":{"enabled":true,"views":["portfolio","sectors","macro"]}}),
    );
    assert!(matches!(
        app.go(Page::Stocks).as_slice(),
        [Intent::Refresh(Feed::Market(3))]
    ));
    assert_eq!(render(&app, 0).0[&11].sub, "→ 관심 업종");
    app.sync_view(true, 1);
    let id = app.view().unwrap().view_id.clone();
    populate_market(&mut app);
    app.sync_view(true, 1);
    assert_eq!(app.view().unwrap().view_id, id);
    for (index, expected) in [(11, 4), (13, 5), (11, 3), (13, 4)] {
        let previous = app.view().unwrap().view_id.clone();
        assert!(
            matches!(app.press(index,Duration::ZERO).as_slice(),[Intent::Refresh(Feed::Market(v))] if *v==expected)
        );
        app.sync_view(true, 1);
        assert_ne!(app.view().unwrap().view_id, previous);
    }
    app.press(13, LONG);
    app.go(Page::Stocks);
    assert_eq!(app.nav.view, 4);
    populate_market(&mut app);
    let old = app.cfg.clone();
    app.cfg["market"]["views"] = json!(["macro", "sectors", "portfolio"]);
    app.apply_config(&old);
    assert_eq!(app.nav.view, 4);
    assert_eq!(render(&app, 0).0[&11].sub, "→ 내 포트폴리오");
    assert!(app.data.market[4].quotes.is_some());
    app.sync_view(true, 2);
    let id = app.view().unwrap().view_id.clone();
    let old = app.cfg.clone();
    app.cfg["market"]["portfolio"] = json!(["000111"]);
    app.apply_config(&old);
    app.sync_view(true, 3);
    assert_eq!(app.view().unwrap().view_id, id);
    assert!(app.data.market[3].quotes.is_none());
    assert!(app.data.market[4].quotes.is_some());
    let old = app.cfg.clone();
    app.cfg["market"]["sectors"] = json!([]);
    app.apply_config(&old);
    app.sync_view(true, 4);
    assert_ne!(app.view().unwrap().view_id, id);
    assert!(app.data.market[4].quotes.is_none());
    app.handle(button(13, 1), false);
    let old = app.cfg.clone();
    app.cfg["market"]["views"] = json!(["macro", "portfolio"]);
    app.apply_config(&old);
    assert_eq!(app.nav.view, 5);
    assert!(app.handle(button(13, 0), false).is_empty());
    assert_eq!(app.nav.view, 5);
}

#[test]
fn single_view_keeps_hold_actions_and_blank_mover_slots_are_inert() {
    let mut app = folder_app();
    let previous = app.cfg.clone();
    app.cfg["ui_lang"] = json!("ko");
    app.cfg["market"] = json!({"enabled":true,"views":["movers"],"movers_count":3});
    app.apply_config(&previous);
    app.press(0, Duration::ZERO);
    app.press(0, Duration::ZERO);
    assert!(app.press(0, Duration::ZERO).is_empty());
    populate_market(&mut app);
    let tiles = render(&app, 0).0;
    assert_eq!(tiles[&11].sub, "업종 등락");
    for i in 0..10 {
        let empty = matches!(i, 3 | 4 | 8 | 9);
        assert_eq!(tiles[&i] == deck::Tile::default(), empty);
        assert_eq!(app.press(i, Duration::ZERO).is_empty(), empty);
    }
    app.data.market[2].quotes.as_mut().unwrap()[0].unavailable = true;
    assert!(app.press(0, Duration::ZERO).is_empty());
    for index in [11, 13] {
        assert!(app.press(index, Duration::ZERO).is_empty());
    }
    assert!(app.data.market[2].quotes.is_some());
    assert!(matches!(
        app.press(11, LONG).as_slice(),
        [Intent::Brightness(_)]
    ));
    app.press(13, LONG);
    assert_eq!(app.nav.folder_path, [(0, 0)]);
    assert_eq!(app.nav.page, Page::Home);
    let old = app.cfg.clone();
    app.cfg["market"]["enabled"] = json!(false);
    app.apply_config(&old);
    assert!(app.go(Page::Stocks).is_empty());
    assert!(!app
        .refreshes()
        .iter()
        .any(|i| matches!(i, Intent::Refresh(Feed::Market(_)))));
    assert_eq!(render(&app, 0).0[&0].sub, "설정에서 증시 켜기");
    assert!(app.press(13, Duration::ZERO).is_empty());
    app.press(13, LONG);
    assert_eq!(app.nav.page, Page::Home);
}

#[test]
fn stock_arrows_follow_saved_order_once_per_press_and_change_with_the_switch() {
    for extra in [false, true] {
        let mut app = App::new(json!({
            "ui_lang":"ko", "feature_page_switching":false,
            "market":{"enabled":true,"views":["portfolio","sectors","macro"]}
        }));
        app.go(Page::Stocks);
        app.sync_view(true, 1);
        for (key, expected) in [(10, 5), (12, 3), (12, 4), (10, 3)] {
            let tile = render(&app, 0).0[&key].clone();
            assert_eq!(
                tile.header,
                if key == 10 {
                    "이전 보기"
                } else {
                    "다음 보기"
                }
            );
            assert_eq!(tile.sub, market::VIEWS[expected].label());
            let old_id = app.view().unwrap().view_id.clone();
            let intents = app.handle(button(key, 1), extra);
            assert!(
                matches!(intents.as_slice(),[Intent::Refresh(Feed::Market(v))] if *v==expected)
            );
            assert!(app.handle(button(key, 1), extra).is_empty());
            assert!(app.handle(button(key, 0), extra).is_empty());
            assert_eq!((app.nav.page, app.nav.view), (Page::Stocks, expected));
            app.sync_view(true, 1);
            assert_ne!(app.view().unwrap().view_id, old_id);
        }
        let old_id = app.view().unwrap().view_id.clone();
        let previous = app.cfg.clone();
        app.cfg["feature_page_switching"] = json!(true);
        app.apply_config(&previous);
        app.sync_view(true, 2);
        assert_ne!(app.view().unwrap().view_id, old_id);
        let tiles = render(&app, 0).0;
        assert_eq!(tiles[&10].header, "이전");
        assert_eq!(tiles[&12].header, "다음");
        assert_eq!(tiles[&10].sub, "머신");
        assert_eq!(tiles[&12].sub, "요약");
        for (key, page) in [(10, Page::Machines), (12, Page::Summary)] {
            app.go(Page::Stocks);
            app.handle(button(key, 1), extra);
            app.handle(button(key, 0), extra);
            assert_eq!((app.nav.page, app.nav.view), (page, 3));
        }
        app.go(Page::Stocks);
        for (key, expected) in [(11, 4), (13, 5)] {
            app.handle(button(key, 1), extra);
            app.handle(button(key, 0), extra);
            assert_eq!((app.nav.page, app.nav.view), (Page::Stocks, expected));
        }
    }
}

#[test]
fn stock_arrows_are_inert_without_another_view_but_page_switching_still_works() {
    for config in [
        json!({"enabled":false}),
        json!({"enabled":true,"views":["macro"]}),
    ] {
        let mut app = App::new(json!({"ui_lang":"ko","market":config}));
        app.go(Page::Stocks);
        let view = app.nav.view;
        for key in [10, 12] {
            assert_eq!(render(&app, 0).0[&key], deck::Tile::default());
            assert!(app.handle(button(key, 1), false).is_empty());
            assert!(app.handle(button(key, 0), false).is_empty());
            assert_eq!((app.nav.page, app.nav.view), (Page::Stocks, view));
        }
        app.cfg["feature_page_switching"] = json!(true);
        for (key, dest) in [(10, Page::Machines), (12, Page::Summary)] {
            app.go(Page::Stocks);
            assert_ne!(render(&app, 0).0[&key], deck::Tile::default());
            app.press(key, Duration::ZERO);
            assert_eq!(app.nav.page, dest);
        }
    }
}

#[test]
fn stock_previous_label_tracks_order_changes_even_when_next_stays_the_same() {
    let mut app = App::new(
        json!({"ui_lang":"en","market":{"enabled":true,"views":["top","macro","portfolio","sectors"]}}),
    );
    app.go(Page::Stocks);
    app.sync_view(true, 1);
    let id = app.view().unwrap().view_id.clone();
    let before = render(&app, 0).0;
    assert_eq!(before[&10].header, "Prev view");
    assert_eq!(before[&12].header, "Next view");
    let previous = app.cfg.clone();
    app.cfg["market"]["views"] = json!(["top", "macro", "sectors", "portfolio"]);
    app.apply_config(&previous);
    app.sync_view(true, 2);
    let after = render(&app, 0).0;
    assert_ne!(id, app.view().unwrap().view_id);
    assert_ne!(before[&10].sub, after[&10].sub);
    assert_eq!(after[&10].sub, "My portfolio");
    assert_eq!(before[&12].sub, after[&12].sub);
}
