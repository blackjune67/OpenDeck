//! Native application discovery and launching.

use crate::{deck, util};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    path::Path,
    process::Command,
};

fn bundle(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute()
        && p.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
}

pub fn installed(path: &str) -> bool {
    bundle(path) && Path::new(path).join("Contents/Info.plist").is_file()
}

/// The app picker's lists: "mine" (apps the user installed) and "system". Anything
/// else (helpers, updaters, background apps under /Library or Application Support)
/// has no group and is left out of the list. A saved key keeps working either way.
pub fn group(path: &str, home: Option<&Path>) -> Option<&'static str> {
    let p = Path::new(path);
    let system = [
        "/System/Applications",
        "/System/Library/CoreServices/Applications",
    ];
    let mine = home.map(|h| h.join("Applications"));
    let in_mine = p.starts_with("/Applications") || mine.is_some_and(|m| p.starts_with(m));
    if system.iter().any(|root| p.starts_with(root))
        || (p.file_name() == Some("Safari.app".as_ref()) && (in_mine || p.starts_with("/System")))
    {
        Some("system")
    } else if in_mine {
        Some("mine")
    } else {
        None
    }
}

/// Installed apps the picker lists, by path, with their group.
pub fn catalog() -> BTreeMap<String, &'static str> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    found()
        .into_iter()
        .filter_map(|p| group(&p, home.as_deref()).map(|g| (p, g)))
        .collect()
}

fn found() -> BTreeSet<String> {
    // Spotlight includes apps installed outside the standard Applications folders.
    let indexed = util::output(util::run(
        Command::new("/usr/bin/mdfind")
            .args(["-0", "kMDItemContentType == 'com.apple.application-bundle'"]),
        "",
        5,
    ))
    .unwrap_or_default();
    let mut paths: BTreeSet<_> = indexed
        .split('\0')
        .filter(|p| installed(p) && !p.contains(".app/Contents/") && !p.contains("/.Trash/"))
        .map(String::from)
        .collect();
    let mut roots = vec![
        Path::new("/Applications").to_owned(),
        Path::new("/System/Applications").to_owned(),
        Path::new("/System/Library/CoreServices/Applications").to_owned(),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(Path::new(&home).join("Applications"));
    }
    for root in roots {
        let mut entries = walkdir::WalkDir::new(root).into_iter();
        while let Some(result) = entries.next() {
            let Ok(entry) = result else { continue };
            let Some(path) = entry.path().to_str() else {
                continue;
            };
            if bundle(path) {
                if entry.file_type().is_dir() {
                    entries.skip_current_dir();
                }
                if installed(path) {
                    paths.insert(path.into());
                }
            }
        }
    }
    paths
}

// Keep the path in argv, never in the script. AppKit's backing scale varies by display.
const ICON: &str = r#"ObjC.import("AppKit");
function run(argv) {
    const icon = $.NSWorkspace.sharedWorkspace.iconForFile(argv[0]);
    icon.size = $.NSMakeSize(196,196);
    icon.lockFocus;
    const bitmap = $.NSBitmapImageRep.alloc.initWithFocusedViewRect($.NSMakeRect(0,0,196,196));
    icon.unlockFocus;
    return ObjC.unwrap(bitmap.representationUsingTypeProperties(4,$.NSDictionary.dictionary).base64EncodedStringWithOptions(0));
}"#;

fn extract(path: &str) -> Option<String> {
    let output = util::output(util::run(
        Command::new("/usr/bin/osascript").args(["-l", "JavaScript", "-e", ICON, path]),
        "",
        10,
    ))?;
    let image = image::load_from_memory_with_format(
        &STANDARD.decode(output).ok()?,
        image::ImageFormat::Png,
    )
    .ok()?;
    let mut png = Cursor::new(Vec::new());
    image
        .resize_exact(196, 196, image::imageops::FilterType::Lanczos3)
        .to_rgba8()
        .write_to(&mut png, image::ImageFormat::Png)
        .ok()?;
    Some(STANDARD.encode(png.into_inner()))
}

pub fn pick(path: &str) -> Option<Value> {
    if !installed(path) {
        return None;
    }
    let icon = extract(path);
    Some(
        json!({"type":"app","path":path,"name":Path::new(path).file_stem()?.to_str()?,
        "fallback":icon.is_none(),"icon":icon.unwrap_or_default()}),
    )
}

pub fn decode(icon: &str) -> Option<image::RgbaImage> {
    if icon.len() > 240000 {
        return None;
    }
    let bytes = STANDARD.decode(icon).ok()?;
    let reader = image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png);
    if reader.into_dimensions().ok()? != (196, 196) {
        return None;
    }
    Some(
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .ok()?
            .to_rgba8(),
    )
}

pub fn valid(key: &Value) -> bool {
    bundle(util::text(&key["path"]))
        && !util::text(&key["name"]).is_empty()
        && key.get("pages").is_none()
        && key["icon"].as_str().is_some_and(|icon| {
            (icon.is_empty() && key["fallback"] == true) || decode(icon).is_some()
        })
}

pub fn tile(key: &Value, en: bool) -> deck::Tile {
    let missing = !installed(util::text(&key["path"]));
    let status = if !missing {
        ""
    } else if en {
        "App not found"
    } else {
        "앱을 찾을 수 없음"
    };
    let mut tile = deck::tile(
        "APP",
        util::text(&key["name"]),
        status,
        if missing { deck::RED } else { deck::DIM },
    );
    tile.app_icon = Some(util::text(&key["icon"]).into());
    tile
}

pub fn launch(path: &str) -> bool {
    // Launch Services activates the existing instance unless -n is requested.
    installed(path)
        && util::output(util::run(Command::new("/usr/bin/open").arg(path), "", 10)).is_some()
}

pub fn open_heattab() {
    util::osa(
        r#"tell application "Google Chrome"
  activate
  if (count of windows) = 0 then make new window
  tell front window to make new tab at end of tabs
end tell"#,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{App, Intent},
        deck::{Device, Event, Renderer},
        presentation::render,
    };

    fn configured(key: Value) -> App {
        let mut page = json!(vec![""; 10]);
        page[3] = key;
        App::new(
            json!({"ui_lang":"en","profiles":{"active":"A","items":[{"id":"A","home_pages":[page]}]}}),
        )
    }

    fn press(app: &mut App) -> String {
        let event = |action| Event {
            index: 3,
            encoder: false,
            action,
        };
        assert!(app.handle(event(1), false).is_empty());
        let [Intent::LaunchApp(path)] = &app.handle(event(0), false)[..] else {
            panic!("missing launch intent")
        };
        path.clone()
    }

    #[test]
    fn app_fallback_and_missing_render_keep_icon_and_slot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Test.app");
        std::fs::create_dir_all(path.join("Contents")).unwrap();
        std::fs::write(path.join("Contents/Info.plist"), "").unwrap();
        let mut key = json!({"type":"app","path":path,"name":"Test","icon":"","fallback":true});
        assert!(valid(&key));
        key["fallback"] = json!(false);
        assert!(!valid(&key));
        key["fallback"] = json!(true);
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(196, 196, image::Rgba([20, 80, 220, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        key["icon"] = json!(STANDARD.encode(bytes.into_inner()));
        assert!(valid(&key));
        let mut app = configured(key);
        let renderer = Renderer::new().unwrap();
        let render = |app: &App| {
            let (tiles, wide) = render(app, 1700000000);
            let icons = renderer.icons(&tiles, &wide).unwrap();
            let png = image::load_from_memory(&icons[&3]).unwrap().into_rgb8();
            assert_eq!(png.dimensions(), (196, 196));
            assert_eq!(png.get_pixel(98, 68).0, [20, 80, 220]);
            (tiles[&3].clone(), png)
        };
        let (before, original) = render(&app);
        assert!(before.sub.is_empty());
        std::fs::rename(&path, dir.path().join("Moved.app")).unwrap();
        let (after, missing) = render(&app);
        assert_eq!(after.sub, "App not found");
        assert_eq!(after.app_icon, before.app_icon);
        assert_eq!(after.title, before.title);
        assert_ne!(original, missing);
        assert!(!launch(&press(&mut app)));
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires a macOS GUI session"]
    fn app_key_launches_then_reopens_same_instance() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("OpenDeck Test.app");
        let log = dir.path().join("events");
        let script = format!(
            r#"property ticks : 0
on run
do shell script "echo launch >> '{}'"
end run
on reopen
do shell script "echo reopen >> '{}'"
quit
end reopen
on idle
set ticks to ticks + 1
if ticks > 15 then quit
return 1
end idle"#,
            log.display(),
            log.display()
        );
        assert!(Command::new("/usr/bin/osacompile")
            .arg("-s")
            .arg("-o")
            .arg(&path)
            .arg("-e")
            .arg(script)
            .status()
            .unwrap()
            .success());
        let mut app = configured(pick(path.to_str().unwrap()).unwrap());
        for expected in ["launch\n", "launch\nreopen\n"] {
            assert!(launch(&press(&mut app)));
            for _ in 0..60 {
                if std::fs::read_to_string(&log).unwrap_or_default() == expected {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            assert_eq!(std::fs::read_to_string(&log).unwrap(), expected);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires exclusive access to a connected Ulanzi"]
    fn app_keys_transfer_real_icon_and_missing_state() {
        let key = pick("/System/Applications/Calculator.app").unwrap();
        assert_eq!(key["fallback"], false);
        let mut app = configured(key.clone());
        app.cfg["profiles"]["items"][0]["home_pages"][0][4] = key;
        app.cfg["profiles"]["items"][0]["home_pages"][0][4]["path"] =
            json!("/missing/Calculator.app");
        let (tiles, wide) = render(&app, 1700000000);
        assert_eq!(tiles[&3].app_icon, tiles[&4].app_icon);
        assert_ne!(tiles[&3].sub, tiles[&4].sub);
        let icons = Renderer::new().unwrap().icons(&tiles, &wide).unwrap();
        assert_ne!(icons[&3], icons[&4]);
        let device = Device::open(&app.cfg).unwrap();
        device
            .send(1, &deck::bundle_icons(&icons).unwrap())
            .unwrap();
    }

    #[test]
    fn picker_groups_keep_user_and_system_apps_and_drop_helpers() {
        let home = Path::new("/Users/sam");
        let g = |p| group(p, Some(home));
        for p in [
            "/Applications/Slack.app",
            "/Applications/Adobe Photoshop/Adobe Photoshop.app",
            "/Users/sam/Applications/Tool.app",
        ] {
            assert_eq!(g(p), Some("mine"), "{p}");
        }
        for p in [
            "/System/Applications/Notes.app",
            "/System/Applications/Utilities/Terminal.app",
            "/System/Library/CoreServices/Applications/Archive Utility.app",
            "/Applications/Safari.app",
            "/System/Cryptexes/App/System/Applications/Safari.app",
        ] {
            assert_eq!(g(p), Some("system"), "{p}");
        }
        for p in [
            "/System/Library/CoreServices/Finder.app",
            "/Library/Application Support/Vendor/Updater.app",
            "/Users/sam/Library/Application Support/JetBrains/jcef Helper.app",
            "/Applicationsish/Odd.app",
            "/Users/other/Applications/Theirs.app",
        ] {
            assert_eq!(g(p), None, "{p}");
        }
        assert_eq!(group("/Users/sam/Applications/Tool.app", None), None);
    }
}
