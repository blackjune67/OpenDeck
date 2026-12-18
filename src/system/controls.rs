//! Native media, volume, brightness, and input controls.

use crate::{
    deck::{tile, Event, Tile},
    util::{list, output, run, text},
};
use serde_json::Value;
use std::{
    collections::VecDeque,
    ffi::{c_char, c_void},
    process::Command,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

pub const LEVELS: [u8; 4] = [20, 50, 80, 100];
pub fn level_index(cfg: &Value) -> usize {
    LEVELS
        .iter()
        .position(|l| cfg["device_brightness"].as_f64() == Some(f64::from(*l)))
        .unwrap_or(2)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Slot {
    pub key: String,
    pub display: bool,
    pub down: bool,
    pub rotation: bool,
}
pub fn has_extra_inputs(cfg: &Value) -> bool {
    model_info(cfg).0 == "D200X"
}

pub fn model_info(cfg: &Value) -> (&'static str, &'static str) {
    // Unset and legacy null settings enable only the shared screen keys.
    match cfg["device_model"].as_str() {
        Some("D200X") => ("D200X", "manual"),
        Some("D200") => ("D200", "manual"),
        _ => ("D200", "default"),
    }
}

pub fn decode(ev: Event, extra: bool, cfg: &Value) -> Option<Slot> {
    let idx = i64::from(ev.index);
    let wire = &cfg["d200x_wire"];
    let slot = |key, display, down, rotation| {
        Some(Slot {
            key,
            display,
            down,
            rotation,
        })
    };
    if ev.encoder {
        let knob = idx - wire["knob_base"].as_i64().unwrap_or(17);
        if !extra || !(0..3).contains(&knob) {
            return None;
        }
        let action = match ev.action {
            2 => "left",
            3 => "right",
            _ => "press",
        };
        return slot(
            format!("knob:{knob}:{action}"),
            false,
            ev.action != 0,
            matches!(ev.action, 2 | 3),
        );
    }
    if ev.action > 1 {
        return None;
    }
    let down = ev.action == 1;
    if idx < 14 {
        return slot(format!("btn:{idx}"), true, down, false);
    }
    if !extra {
        return None;
    }
    let p = idx - wire["phys_base"].as_i64().unwrap_or(15);
    if (0..2).contains(&p) {
        return slot(format!("phys:{p}"), false, down, false);
    }
    if let Some(base) = wire["knob_press_base"].as_i64() {
        let k = idx - base;
        if (0..3).contains(&k) {
            return slot(format!("knob:{k}:press"), false, down, false);
        }
    }
    None
}
fn profiles(cfg: &Value) -> &[Value] {
    list(&cfg["profiles"]["items"])
}
pub fn profile(cfg: &Value) -> &Value {
    let current = &cfg["profiles"]["active"];
    profiles(cfg)
        .iter()
        .find(|p| &p["id"] == current)
        .or_else(|| profiles(cfg).first())
        .unwrap_or(&Value::Null)
}
/// The profile after the active one, in list order, wrapping to the first.
/// `None` with fewer than two profiles: there is nothing to switch to.
pub fn next_profile(cfg: &Value) -> Option<&str> {
    let items = profiles(cfg);
    if items.len() < 2 {
        return None;
    }
    let current = &profile(cfg)["id"];
    let at = items.iter().position(|p| &p["id"] == current).unwrap_or(0);
    items[(at + 1) % items.len()]["id"].as_str()
}
pub fn profile_exists(cfg: &Value, id: &str) -> bool {
    profiles(cfg).iter().any(|p| p["id"] == id)
}
pub fn assignment<'a>(cfg: &'a Value, key: &str) -> Option<&'a str> {
    let active = profile(cfg);
    let value = if key.starts_with("btn:") && !active.is_null() {
        &active["assignments"][key]
    } else if active["physical"].is_object() {
        &active["physical"][key]
    } else {
        cfg["input_actions"].get(key).unwrap_or(&cfg["inputs"][key])
    };
    value.as_str().filter(|s| !s.is_empty())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Volume(i32),
    Brightness(i32),
    Media(u32),
}
#[derive(Debug, PartialEq, Eq)]
pub enum Action<'a> {
    None,
    System(Job),
    Deck(i32),
    Page(u8),
    Next(i8),
    Up,
    Home,
    Refresh,
    Profile(&'a str),
    /// The next profile in list order (`profile_next`). Presses only, never knob turns.
    ProfileNext,
}
/// macOS system key codes (NX_KEYTYPE_*) sent through `Job::Media`.
pub const MUTE_KEY: u32 = 7;

pub fn action(a: &str, rotation: bool) -> Option<Action<'_>> {
    let result = match a {
        "none" => Action::None,
        "volume_up" => Action::System(Job::Volume(1)),
        "volume_down" => Action::System(Job::Volume(-1)),
        "brightness_up" => Action::System(Job::Brightness(1)),
        "brightness_down" => Action::System(Job::Brightness(-1)),
        "media_play_pause" => Action::System(Job::Media(16)),
        "media_next" => Action::System(Job::Media(17)),
        "media_previous" => Action::System(Job::Media(18)),
        // NX_KEYTYPE_MUTE: toggles the system output mute.
        "media_mute" => Action::System(Job::Media(MUTE_KEY)),
        "device_brightness_up" => Action::Deck(1),
        "device_brightness_down" => Action::Deck(-1),
        "up" => Action::Up,
        "home" => Action::Home,
        "page_next" => Action::Next(1),
        "page_prev" => Action::Next(-1),
        "refresh" => Action::Refresh,
        "profile_next" => Action::ProfileNext,
        _ => match a.split_once(':')? {
            ("page", n) => Action::Page(n.parse().ok()?),
            ("profile", id) => Action::Profile(id),
            _ => return None,
        },
    };
    if rotation
        && !matches!(
            result,
            Action::None
                | Action::Deck(_)
                | Action::System(Job::Volume(_) | Job::Brightness(_) | Job::Media(17 | 18))
        )
    {
        return None;
    }
    Some(result)
}
pub type ActionSpec = (&'static str, &'static str, bool, bool);
pub const ACTIONS: &[ActionSpec] = &[
    ("none", "None", true, false),
    ("page", "Go to page", false, true),
    ("up", "Up", false, false),
    ("home", "Home", false, false),
    ("page_next", "Next page", false, false),
    ("page_prev", "Previous page", false, false),
    ("refresh", "Refresh now", false, false),
    ("device_brightness_up", "Device brightness up", true, false),
    (
        "device_brightness_down",
        "Device brightness down",
        true,
        false,
    ),
    ("profile_next", "Switch profile", false, false),
    // Kept for keys saved before `profile_next`: they still switch to one profile.
    ("profile", "Switch to profile", false, true),
    ("volume_up", "Volume up", true, false),
    ("volume_down", "Volume down", true, false),
    ("brightness_up", "Screen brightness up", true, false),
    ("brightness_down", "Screen brightness down", true, false),
    ("media_play_pause", "Play / pause", false, false),
    ("media_previous", "Previous track", true, false),
    ("media_next", "Next track", true, false),
    ("media_mute", "Mute", false, false),
];

pub fn action_spec(action: &str) -> Option<&'static ActionSpec> {
    let base = action.split(':').next().unwrap();
    ACTIONS
        .iter()
        .find(|&&(id, _, _, prefix)| id == base && (prefix || id == action))
}

pub fn navigation(id: &str, en: bool) -> Option<crate::deck::Tile> {
    let (symbol, english, korean) = match id {
        "up" => ("↑", "Up", "상위로"),
        "home" => ("⌂", "Home", "홈"),
        "page_next" => ("▶", "Next page", "다음 페이지"),
        "page_prev" => ("◀", "Previous page", "이전 페이지"),
        _ => return None,
    };
    Some(tile(
        "",
        symbol,
        if en { english } else { korean },
        crate::deck::DIM,
    ))
}

pub fn media_label(id: &str, en: bool) -> Option<&'static str> {
    let ko = match id {
        "media_previous" => "이전 곡",
        "media_play_pause" => "재생/일시정지",
        "media_next" => "다음 곡",
        "media_mute" => "소리 끄기",
        _ => return None,
    };
    Some(if en { action_spec(id)?.1 } else { ko })
}

/// A media key: its name small at the top and its symbol below, the same on a home or folder
/// slot and on an assigned key or button.
pub fn media_tile(id: &str, en: bool) -> Option<Tile> {
    use crate::deck::Symbol;
    let symbol = match id {
        "media_previous" => Symbol::Previous,
        "media_play_pause" => Symbol::PlayPause,
        "media_next" => Symbol::Next,
        "media_mute" => Symbol::Mute,
        _ => return None,
    };
    let mut t = tile(media_label(id, en)?, "", "", "#7aa2f7");
    t.symbol = Some(symbol);
    // The name is already in the deck's language.
    t.raw_header = true;
    Some(t)
}

/// The deck's Korean name for an action, matching the dashboard's wording.
/// Media keys use the same short names as the home media shortcuts.
fn korean_action(id: &str) -> Option<&'static str> {
    if let Some(name) = media_label(id, false) {
        return Some(name);
    }
    Some(match id {
        "none" => "지정 안 함",
        "up" => "상위로",
        "home" => "홈",
        "page_next" => "다음 페이지",
        "page_prev" => "이전 페이지",
        "refresh" => "지금 새로고침",
        "device_brightness_up" => "기기 밝기 올리기",
        "device_brightness_down" => "기기 밝기 내리기",
        "profile_next" => "프로필 전환",
        "volume_up" => "음량 올리기",
        "volume_down" => "음량 내리기",
        "brightness_up" => "화면 밝기 올리기",
        "brightness_down" => "화면 밝기 내리기",
        _ => return None,
    })
}

/// A profile key's tile, named in the deck's language. The header is set here (raw),
/// so the English pass in `locale::render` leaves it alone.
pub fn action_tile(cfg: &Value, a: &str, en: bool) -> Tile {
    if let Some(t) = media_tile(a, en) {
        return t;
    }
    let (base, arg) = a.split_once(':').unwrap_or((a, ""));
    let (english, korean) = [
        ("device_brightness", ("DECK", "기기")),
        ("brightness", ("BRIGHT", "밝기")),
        ("volume", ("VOLUME", "음량")),
        ("profile", ("PROFILE", "프로필")),
        ("refresh", ("REFRESH", "새로고침")),
        ("page", ("PAGE", "페이지")),
    ]
    .into_iter()
    .find(|(p, _)| base.starts_with(p))
    .map_or(("ACTION", "동작"), |(_, h)| h);
    let label = action_spec(a).map_or(a, |spec| spec.1);
    let title = match base {
        "page" if !arg.is_empty() && en => format!("Go to page {arg}"),
        "page" if !arg.is_empty() => format!("{arg}페이지로 이동"),
        "profile" => profiles(cfg)
            .iter()
            .find(|p| p["id"] == arg)
            .map_or(arg, |p| text(&p["name"]))
            .into(),
        _ if en => label.into(),
        _ => korean_action(base).unwrap_or(label).into(),
    };
    let mut t = tile(if en { english } else { korean }, title, "", "#7aa2f7");
    t.bg = "#1a1b26".into();
    t.raw_header = true;
    t
}
#[derive(Default)]
struct Pending {
    volume: i32,
    brightness: i32,
    media: VecDeque<u32>,
}
impl Pending {
    fn add(&mut self, job: Job) {
        match job {
            Job::Volume(n) => self.volume = self.volume.saturating_add(n),
            Job::Brightness(n) => self.brightness = self.brightness.saturating_add(n),
            Job::Media(k) => self.media.push_back(k),
        }
    }
    fn take(&mut self) -> Option<Job> {
        if let Some(k) = self.media.pop_front() {
            return Some(Job::Media(k));
        }
        for (n, kind) in [
            (&mut self.volume, Job::Volume as fn(i32) -> Job),
            (&mut self.brightness, Job::Brightness),
        ] {
            if *n != 0 {
                let batch = (*n).clamp(-16, 16);
                *n -= batch;
                return Some(kind(batch));
            }
        }
        None
    }
}
#[derive(Default)]
struct Queue {
    pending: Mutex<Pending>,
    wake: Condvar,
}
pub struct System(Arc<Queue>);
impl System {
    pub fn new() -> Self {
        let q = Arc::new(Queue::default());
        let work = q.clone();
        std::thread::spawn(move || {
            let mut backend = Mac::default();
            loop {
                let mut queue = work.pending.lock().unwrap();
                let job = loop {
                    if let Some(job) = queue.take() {
                        break job;
                    }
                    queue = work.wake.wait(queue).unwrap();
                };
                drop(queue);
                backend.perform(job);
            }
        });
        Self(q)
    }
    pub fn send(&self, job: Job) {
        self.0.pending.lock().unwrap().add(job);
        self.0.wake.notify_one();
    }
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    static kAXTrustedCheckOptionPrompt: *const c_void;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
    fn CFRelease(object: *const c_void);
}

/// Asks macOS to show its Accessibility permission dialog. A process started from a terminal
/// is judged by that terminal app, so that is the app the dialog names.
fn request_accessibility() {
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let options = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
            (&raw const kCFTypeDictionaryValueCallBacks).cast(),
        );
        if !options.is_null() {
            AXIsProcessTrustedWithOptions(options);
            CFRelease(options);
        }
    }
}

const NO_OVERLAY_WARNING: &str = "warning: Accessibility permission is missing, so volume and \
brightness change without the macOS overlay. Allow the app that starts opendeck (your \
terminal, or opendeck itself) in System Settings > Privacy & Security > Accessibility, then \
restart opendeck.";
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGEventPost(tap: u32, event: *mut c_void);
}
#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}
#[repr(C)]
struct Point {
    x: f64,
    y: f64,
}
fn native_key(key: u32) -> bool {
    with_native_key_events(
        key,
        |event| unsafe { CGEventPost(0, event) },
        || std::thread::sleep(Duration::from_millis(30)),
    )
}

fn with_native_key_events(
    key: u32,
    mut post: impl FnMut(*mut c_void),
    mut hold: impl FnMut(),
) -> bool {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let class = objc_getClass(c"NSEvent".as_ptr());
        let make: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            u64,
            Point,
            u64,
            f64,
            isize,
            *mut c_void,
            i16,
            isize,
            isize,
        ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        let cg: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let event_sel=sel_registerName(c"otherEventWithType:location:modifierFlags:timestamp:windowNumber:context:subtype:data1:data2:".as_ptr());
        let cg_sel = sel_registerName(c"CGEvent".as_ptr());
        let mut ok = !class.is_null();
        for state in [0xa, 0xb] {
            if !ok {
                break;
            }
            let ev = make(
                class,
                event_sel,
                14,
                Point { x: 0., y: 0. },
                state << 8,
                0.,
                0,
                std::ptr::null_mut(),
                8,
                ((key << 16) | ((state as u32) << 8)) as isize,
                -1,
            );
            let event = cg(ev, cg_sel);
            ok = !event.is_null();
            if ok {
                post(event);
            }
            if state == 0xa && ok {
                hold();
            }
        }
        objc_autoreleasePoolPop(pool);
        ok
    }
}
#[repr(C)]
struct AudioAddress {
    selector: u32,
    scope: u32,
    element: u32,
}
#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyData(
        id: u32,
        addr: *const AudioAddress,
        qual_size: u32,
        qual: *const c_void,
        size: *mut u32,
        out: *mut c_void,
    ) -> i32;
    fn AudioObjectSetPropertyData(
        id: u32,
        addr: *const AudioAddress,
        qual_size: u32,
        qual: *const c_void,
        size: u32,
        data: *const c_void,
    ) -> i32;
}
fn volume(delta: f32) -> bool {
    let mut id = 0u32;
    let mut size = 4;
    let addr = AudioAddress {
        selector: u32::from_be_bytes(*b"dOut"),
        scope: u32::from_be_bytes(*b"glob"),
        element: 0,
    };
    if unsafe {
        AudioObjectGetPropertyData(
            1,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&mut id as *mut u32).cast(),
        )
    } != 0
        || id == 0
    {
        return false;
    }
    let addr = AudioAddress {
        selector: u32::from_be_bytes(*b"vmvc"),
        scope: u32::from_be_bytes(*b"outp"),
        element: 0,
    };
    let mut val = 0f32;
    size = 4;
    if unsafe {
        AudioObjectGetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            (&mut val as *mut f32).cast(),
        )
    } != 0
    {
        return false;
    }
    val = (val + delta).clamp(0., 1.);
    (unsafe {
        AudioObjectSetPropertyData(
            id,
            &addr,
            0,
            std::ptr::null(),
            4,
            (&val as *const f32).cast(),
        )
    }) == 0
}
fn framework(name: &str) -> Option<libloading::Library> {
    unsafe {
        libloading::Library::new(format!(
            "/System/Library/PrivateFrameworks/{name}.framework/{name}"
        ))
    }
    .ok()
}
fn brightness(library: &libloading::Library, delta: f32) -> Option<bool> {
    unsafe {
        let display = CGMainDisplayID();
        let get = library
            .get::<unsafe extern "C" fn(u32, *mut f32) -> i32>(b"DisplayServicesGetBrightness\0")
            .ok()?;
        let set = library
            .get::<unsafe extern "C" fn(u32, f32) -> i32>(b"DisplayServicesSetBrightness\0")
            .ok()?;
        let mut v = 0.;
        Some(get(display, &mut v) == 0 && set(display, (v + delta).clamp(0., 1.)) == 0)
    }
}
fn media_remote(key: u32) -> Option<bool> {
    // Route transport keys to the system's Now Playing session without injecting keyboard input.
    let command = match key {
        16 => 2,
        17 => 4,
        18 => 5,
        _ => return None,
    };
    let library = framework("MediaRemote")?;
    unsafe {
        let send = library
            .get::<unsafe extern "C" fn(u32, *const c_void) -> bool>(b"MRMediaRemoteSendCommand\0")
            .ok()?;
        Some(send(command, std::ptr::null()))
    }
}
fn toggle_mute() {
    let _ = run(
        Command::new("osascript").args([
            "-e",
            "set volume output muted not (output muted of (get volume settings))",
        ]),
        "",
        5,
    );
}
fn script_key(k: u32) {
    let script = format!(
        r#"ObjC.import('AppKit');
function post(k, down) {{
  var data1 = (k << 16) | ((down ? 0xa : 0xb) << 8);
  var e = $.NSEvent.otherEventWithTypeLocationModifierFlagsTimestampWindowNumberContextSubtypeData1Data2(
    14, $.NSMakePoint(0, 0), down ? 0xa00 : 0xb00, 0, 0, 0, 8, data1, -1);
  $.CGEventPost(0, e.CGEvent);
}}
post({k},true); post({k},false);"#
    );
    let _ = run(
        Command::new("osascript").args(["-l", "JavaScript", "-e", &script]),
        "",
        5,
    );
}
fn direct_step_count(
    steps: i32,
    key: u32,
    trusted: bool,
    mut press: impl FnMut(u32) -> bool,
    mut gap: impl FnMut(),
) -> i32 {
    let mut remaining = steps.unsigned_abs();
    while trusted && remaining > 0 && press(key) {
        remaining -= 1;
        if remaining > 0 {
            gap();
        }
    }
    steps.signum() * remaining as i32
}

fn send_media(
    key: u32,
    trusted: bool,
    native: impl FnOnce(u32) -> bool,
    remote: impl FnOnce(u32) -> bool,
    fallback: impl FnOnce(u32),
) {
    if !(if trusted { native(key) } else { remote(key) }) {
        fallback(key);
    }
}

#[derive(Default)]
struct Mac {
    trust: Option<(Instant, bool)>,
    // Whether the missing-permission warning was given; once per run.
    warned: bool,
    level: Option<f64>,
    display: Option<Option<libloading::Library>>,
}
impl Mac {
    fn trusted(&mut self) -> bool {
        if self
            .trust
            .is_none_or(|(t, _)| t.elapsed() >= Duration::from_secs(5))
        {
            self.trust = Some((Instant::now(), unsafe { AXIsProcessTrusted() }));
        }
        self.trust.unwrap().1
    }
    fn perform(&mut self, job: Job) {
        let trusted = self.trusted();
        let (steps, key, audio) = match job {
            Job::Volume(n) => (n, if n > 0 { 0 } else { 1 }, true),
            Job::Brightness(n) => (n, if n > 0 { 2 } else { 3 }, false),
            Job::Media(k) => {
                send_media(
                    k,
                    trusted,
                    native_key,
                    |k| media_remote(k).unwrap_or(false),
                    // Mute has no Now Playing command; AppleScript toggles it without accessibility.
                    |k| {
                        if k == MUTE_KEY {
                            toggle_mute()
                        } else {
                            script_key(k)
                        }
                    },
                );
                return;
            }
        };
        if !trusted && !self.warned {
            self.warned = true;
            eprintln!("{NO_OVERLAY_WARNING}");
            request_accessibility();
        }
        let remaining = direct_step_count(steps, key, trusted, native_key, || {
            std::thread::sleep(Duration::from_millis(20))
        });
        if remaining == 0 {
            return;
        }
        let delta = f64::from(remaining);
        if audio {
            if volume((delta * 0.005) as f32) {
                self.level = None;
                return;
            }
            let level = self.level.get_or_insert_with(|| {
                output(run(
                    Command::new("osascript")
                        .args(["-e", "output volume of (get volume settings)"]),
                    "",
                    5,
                ))
                .and_then(|v| v.parse().ok())
                .unwrap_or(50.)
            });
            *level = (*level + delta * 0.5).clamp(0., 100.);
            let _ = run(
                Command::new("osascript").args([
                    "-e",
                    &format!("set volume output volume {}", level.round_ties_even()),
                ]),
                "",
                5,
            );
        } else {
            let display = self
                .display
                .get_or_insert_with(|| framework("DisplayServices"));
            if !display
                .as_ref()
                .and_then(|d| brightness(d, (delta / 16.) as f32))
                .unwrap_or(false)
            {
                for _ in 0..remaining.unsigned_abs() {
                    script_key(key);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn creates_native_media_events_without_posting_to_the_user_session() {
        for key in [0, 1, 2, 3, 16, 17, 18] {
            let mut events = 0;
            let mut holds = 0;
            assert!(with_native_key_events(
                key,
                |event| {
                    assert!(!event.is_null());
                    events += 1;
                },
                || holds += 1
            ));
            assert_eq!((events, holds), (2, 1));
        }
    }

    #[test]
    #[ignore = "requires active macOS audio output"]
    fn macos_frameworks_accept_direct_control() {
        assert!(
            volume(0.),
            "CoreAudio could not read and reapply the output level"
        );
        let display = framework("DisplayServices").expect("DisplayServices available");
        // External monitors can reject DisplayServices operations. Verify that the symbols resolve
        // on these Macs as well, then let the application try its native key fallback.
        assert!(brightness(&display, 0.).is_some());
        let remote = framework("MediaRemote").expect("MediaRemote available");
        assert!(unsafe {
            remote.get::<unsafe extern "C" fn(u32, *const c_void) -> bool>(
                b"MRMediaRemoteSendCommand\0",
            )
        }
        .is_ok());
    }

    #[test]
    fn only_explicit_d200x_enables_extra_inputs() {
        for cfg in [
            json!({}),
            json!({"device_model":null}),
            json!({"device_model":"auto"}),
        ] {
            assert_eq!(model_info(&cfg), ("D200", "default"));
            assert!(!has_extra_inputs(&cfg));
        }
        assert_eq!(
            model_info(&json!({"device_model":"D200"})),
            ("D200", "manual")
        );
        assert_eq!(
            model_info(&json!({"device_model":"D200X"})),
            ("D200X", "manual")
        );
    }

    #[test]
    fn assignments_profiles_models_and_overlays() {
        let config = json!({
            "device_brightness":50,"device_model":"D200X",
            "input_actions":{"btn:0":"volume_up","phys:0":"profile:B","knob:0:right":"media_next"},
            "profiles":{"active":"B","items":[{"id":"A","assignments":{}},{"id":"B","assignments":{"btn:0":"brightness_down","btn:1":"none","btn:2":"device_brightness_up"}}]}
        });
        assert_eq!(level_index(&config), 1);
        assert!(has_extra_inputs(&config));
        let display = |slot| action_tile(&config, assignment(&config, slot).unwrap(), true);
        let brightness = display("btn:0");
        let deck = display("btn:2");
        assert_eq!(
            (&*brightness.header, &*brightness.title),
            ("BRIGHT", "Screen brightness down")
        );
        assert_eq!(
            (&*deck.header, &*deck.title),
            ("DECK", "Device brightness up")
        );
        assert_eq!(assignment(&config, "btn:1"), Some("none"));
        for (index, encoder, action_code, key) in [
            (15, false, 1, "phys:0"),
            (17, true, 3, "knob:0:right"),
            (19, true, 0, "knob:2:press"),
        ] {
            let e = Event {
                index,
                encoder,
                action: action_code,
            };
            assert!(decode(e, false, &config).is_none());
            assert_eq!(decode(e, true, &config).unwrap().key, key);
        }
        let wire = json!({"d200x_wire":{"phys_base":22,"knob_base":30,"knob_press_base":40}});
        assert_eq!(
            decode(
                Event {
                    index: 41,
                    encoder: false,
                    action: 1
                },
                true,
                &wire
            )
            .unwrap()
            .key,
            "knob:1:press"
        );
        assert_eq!(
            action("media_previous", true),
            Some(Action::System(Job::Media(18)))
        );
        assert!(action("media_play_pause", true).is_none());
        // Mute is a press: buttons, knob presses and keys, never a knob turn.
        assert_eq!(
            action("media_mute", false),
            Some(Action::System(Job::Media(MUTE_KEY)))
        );
        assert!(action("media_mute", true).is_none());
        assert_eq!(action_spec("media_mute").map(|s| s.1), Some("Mute"));
        assert_eq!(media_label("media_mute", false), Some("소리 끄기"));
        assert_eq!(media_label("media_mute", true), Some("Mute"));
        let tile = action_tile(&json!({}), "media_mute", true);
        assert_eq!((tile.header.as_str(), tile.title.as_str()), ("Mute", ""));
        assert_eq!(tile.symbol, Some(crate::deck::Symbol::Mute));
        // An assigned media key looks the same as the media key on a home slot.
        assert_eq!(Some(tile), media_tile("media_mute", true));
        // Profile keys follow the deck language: Korean names and headers on a Korean deck.
        let cfg = json!({"profiles":{"active":"A","items":[{"id":"A","name":"Work"}]}});
        for (id, ko, en) in [
            (
                "volume_up",
                ("음량", "음량 올리기"),
                ("VOLUME", "Volume up"),
            ),
            ("media_mute", ("소리 끄기", ""), ("Mute", "")),
            ("media_next", ("다음 곡", ""), ("Next track", "")),
            (
                "brightness_down",
                ("밝기", "화면 밝기 내리기"),
                ("BRIGHT", "Screen brightness down"),
            ),
            (
                "device_brightness_up",
                ("기기", "기기 밝기 올리기"),
                ("DECK", "Device brightness up"),
            ),
            (
                "refresh",
                ("새로고침", "지금 새로고침"),
                ("REFRESH", "Refresh now"),
            ),
            (
                "profile_next",
                ("프로필", "프로필 전환"),
                ("PROFILE", "Switch profile"),
            ),
            ("profile:A", ("프로필", "Work"), ("PROFILE", "Work")),
            (
                "page:3",
                ("페이지", "3페이지로 이동"),
                ("PAGE", "Go to page 3"),
            ),
        ] {
            for (lang, (header, title)) in [(false, ko), (true, en)] {
                let t = action_tile(&cfg, id, lang);
                assert_eq!(
                    (t.header.as_str(), t.title.as_str()),
                    (header, title),
                    "{id} en={lang}"
                );
            }
        }
        assert!(action("does_not_exist", false).is_none());
    }

    #[test]
    fn trusted_keys_and_untrusted_direct_control_cover_each_direction() {
        for (steps, key) in [(4, 0), (-4, 1), (4, 2), (-4, 3)] {
            let mut events = Vec::new();
            let mut gaps = 0;
            assert_eq!(
                direct_step_count(
                    steps,
                    key,
                    true,
                    |key| {
                        events.push(key);
                        true
                    },
                    || gaps += 1
                ),
                0
            );
            assert_eq!(events, vec![key; 4]);
            assert_eq!(gaps, 3);
            assert_eq!(
                direct_step_count(
                    steps,
                    key,
                    false,
                    |_| panic!("key injection was attempted"),
                    || {}
                ),
                steps
            );
            let mut count = 0;
            assert_eq!(
                direct_step_count(
                    steps,
                    key,
                    true,
                    |_| {
                        count += 1;
                        count == 1
                    },
                    || {}
                ),
                steps.signum() * 3
            );
        }
        for key in 16..=18 {
            send_media(
                key,
                true,
                |k| {
                    assert_eq!(key, k);
                    true
                },
                |_| panic!("used untrusted path"),
                |_| panic!("used fallback"),
            );
            send_media(
                key,
                false,
                |_| panic!("used native events"),
                |k| {
                    assert_eq!(key, k);
                    true
                },
                |_| panic!("used fallback"),
            );
            send_media(
                key,
                false,
                |_| panic!("used native events"),
                |_| false,
                |k| assert_eq!(key, k),
            );
        }
    }

    #[test]
    fn system_queue_coalesces_and_prioritizes_media_without_reordering() {
        let mut q = Pending::default();
        for job in [
            Job::Volume(25),
            Job::Volume(-3),
            Job::Brightness(-2),
            Job::Brightness(1),
            Job::Media(16),
            Job::Media(17),
            Job::Media(18),
        ] {
            q.add(job);
        }
        assert_eq!(
            std::iter::from_fn(|| q.take()).collect::<Vec<_>>(),
            [
                Job::Media(16),
                Job::Media(17),
                Job::Media(18),
                Job::Volume(16),
                Job::Volume(6),
                Job::Brightness(-1)
            ]
        );
    }
}
