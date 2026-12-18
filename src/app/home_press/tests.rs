use super::*;
use crate::{presentation::render, system::controls::Job};
use serde_json::{json, Value};

fn event(index: u8, action: u8) -> Event {
    Event {
        index,
        action,
        encoder: false,
    }
}

fn deck() -> App {
    let mut row = json!(vec![""; 10]);
    row[0] = json!({"type":"press","tap":"summary","long_press":"volume_up"});
    row[1] = json!({"type":"press","tap":"machines","long_press":"volume_up"});
    row[2] = json!({"type":"press","tap":"stocks","long_press":"volume_up"});
    row[3] = json!({"type":"app","name":"Test","path":"/Applications/Test.app","long_press":"volume_up"});
    row[4] = json!({"name":"Work","pages":[row],"long_press":"volume_up"});
    row[5] = json!({"type":"press","tap":"","long_press":"volume_up"});
    App::new(json!({
        "layout_format":2,"ui_lang":"en",
        "profiles":{"active":"A","items":[{"id":"A","home_pages":[row],
        "assignments":{"btn:10":"media_next","btn:12":{"type":"app","path":"/Applications/A.app"}},
        "long_press":{"btn:10":"volume_up","btn:11":"volume_up","btn:12":"volume_up","btn:13":"volume_up"},
        "physical":{"phys:0":"media_mute","knob:0:press":"volume_down"}}]}
    }))
}

fn gesture(app: &mut App, i: u8, duration: Duration) -> Vec<Intent> {
    assert!(app.handle(event(i, 1), true).is_empty());
    let start = app
        .presses
        .pressed
        .get_mut(&i)
        .expect("must wait for release");
    *start -= duration;
    assert!(app.handle(event(i, 1), true).is_empty());
    app.handle(event(i, 0), true)
}

#[test]
fn one_action_on_release_for_layout_and_shared_keys() {
    for i in [0, 1, 2, 3, 4, 5, 10, 11, 12, 13] {
        let mut app = deck();
        assert!(
            matches!(
                gesture(&mut app, i, LONG).as_slice(),
                [Intent::System(Job::Volume(1))]
            ),
            "key {i}"
        );
        assert!(app.handle(event(i, 0), true).is_empty());
        assert!(app.nav.folder_path.is_empty());
        assert_eq!(app.nav.page, Page::Home);
        let tap = gesture(&mut app, i, Duration::ZERO);
        match i {
            0 => assert_eq!(app.nav.page, Page::Summary),
            1 => assert_eq!(app.nav.page, Page::Machines),
            2 => assert_eq!(app.nav.page, Page::Stocks),
            3 | 12 => assert!(matches!(tap.as_slice(), [Intent::LaunchApp(_)])),
            4 => assert_eq!(app.nav.folder_path, [(0, 4)]),
            10 => assert!(matches!(tap.as_slice(), [Intent::System(Job::Media(17))])),
            11 => assert!(!tap.is_empty()),
            _ => assert!(tap.is_empty()),
        }
    }
}

#[test]
fn display_holds_are_scoped_to_the_current_layout_and_never_apply_on_features() {
    let mut app = deck();
    assert_eq!(app.shortcuts()[0], "summary");
    let (tiles, _) = render(&app, 1700000000);
    assert_eq!(tiles[&5].header, "Hold");
    assert!(tiles[&11].sub.contains("Volume up"));
    gesture(&mut app, 4, Duration::ZERO);
    assert_eq!(app.home_hold(0), Some("volume_up"));
    assert_eq!(app.home_hold(4), None);
    assert!(matches!(
        gesture(&mut app, 0, LONG).as_slice(),
        [Intent::System(Job::Volume(1))]
    ));
    for page in Page::ALL.into_iter().filter(|page| *page != Page::Home) {
        app.go(page);
        for i in 0..14 {
            assert_eq!(app.home_hold(i), None);
            assert!(app.home_press(event(i, 1)).is_none());
        }
    }
    app.go(Page::Stocks);
    assert!(matches!(
        gesture(&mut app, 11, LONG).as_slice(),
        [Intent::Brightness(_)]
    ));
    app.go(Page::Summary);
    gesture(&mut app, 13, LONG);
    assert!(app.nav.summary_info);
}

#[test]
fn changing_layout_or_disconnecting_cancels_pending_actions_and_physical_inputs_stay_immediate() {
    let mut app = deck();
    app.handle(event(0, 1), true);
    let before = app.cfg.clone();
    app.cfg["profiles"]["items"][0]["home_pages"][0][0] = Value::from("machines");
    app.reconcile_view(&before);
    assert!(app.handle(event(0, 0), true).is_empty());
    assert_eq!(app.nav.page, Page::Home);
    app.handle(event(3, 1), true);
    app.release_presses();
    assert!(app.handle(event(3, 0), true).is_empty());
    app.handle(event(13, 1), true);
    app.message("notice", vec![], 1);
    assert!(app.handle(event(13, 0), true).is_empty());
    assert!(matches!(
        app.handle(event(15, 1), true).as_slice(),
        [Intent::System(Job::Media(_))]
    ));
    assert!(matches!(
        app.handle(
            Event {
                index: 17,
                encoder: true,
                action: 1
            },
            true
        )
        .as_slice(),
        [Intent::System(Job::Volume(-1))]
    ));
}
