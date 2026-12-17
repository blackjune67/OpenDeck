//! 키 할당 오버레이. 입력과 같은 [`App::display_binding`] 우선순위를 쓴다.

use crate::app::{App, Binding};
use crate::deck::{self, Tiles, Wide};
use crate::system::{apps, controls};

pub(super) fn inputs(app: &App, tiles: &mut Tiles, wide: &mut Wide) {
    let en = app.en();
    for i in 0..14 {
        match app.display_binding(i) {
            Some(Binding::App(assigned)) => {
                tiles.insert(i, apps::tile(assigned, en));
            }
            Some(Binding::Action(id)) => {
                if let Some(nav) = controls::navigation(id, en) {
                    if i == 13 {
                        *wide = Wide::message(&nav.sub, &[]);
                    }
                    tiles.insert(i, nav);
                } else if id == "none" {
                    tiles.insert(i, deck::Tile::default());
                } else {
                    tiles.insert(i, controls::action_tile(&app.cfg, id, en));
                }
            }
            None => {}
        }
    }
    if let Some(i) = app.fallback_home() {
        let nav = controls::navigation("home", en).unwrap();
        if i == 13 {
            *wide = Wide::message(&nav.sub, &[]);
        }
        tiles.insert(i, nav);
    }
}
