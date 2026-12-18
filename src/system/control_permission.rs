//! Permission to post system key events. Check in the same process that calls CGEventPost.
use crate::util::{output, run};
use std::{
    process::Command,
    sync::{LazyLock, Mutex},
};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
}

/// Read-only. The controls worker checks this once per job, including after revocation.
pub fn granted() -> bool {
    unsafe { CGPreflightPostEventAccess() }
}

/// Only an explicit user action may prompt. A request can return before the user decides.
pub fn request() {
    static REQUEST: Mutex<()> = Mutex::new(());
    if let Ok(_guard) = REQUEST.try_lock() {
        if !granted() {
            unsafe {
                CGRequestPostEventAccess();
            }
        }
    }
}

fn pane_for_version(version: &str) -> &'static str {
    let mut parts = version.trim().split('.');
    let major = parts.next().and_then(|v| v.parse::<u32>().ok());
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok();
    match (major, minor) {
        (Some(26), _) => "accessibility",
        (Some(27), Some(0..=2)) => "deviceControl",
        (Some(27), Some(_)) => "override",
        _ => "privacy",
    }
}

pub fn pane() -> &'static str {
    static PANE: LazyLock<&str> = LazyLock::new(|| {
        let version = output(run(
            Command::new("/usr/bin/sw_vers").arg("-productVersion"),
            "",
            2,
        ));
        pane_for_version(version.as_deref().unwrap_or_default())
    });
    *PANE
}

pub fn packaged() -> bool {
    std::env::current_exe().is_ok_and(|path| path.ends_with("Contents/Helpers/opendeck"))
}

pub fn open_settings() -> bool {
    // On 27.3 the existing Accessibility link leads to System & App Protection Override.
    let open = |url: &str| {
        run(Command::new("/usr/bin/open").arg(url), "", 5).is_ok_and(|o| o.status.success())
    };
    open("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility")
        || open("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_pane_tracks_the_macos_privacy_settings_split() {
        for (version, expected) in [
            ("26.3.1", "accessibility"),
            ("27", "deviceControl"),
            ("27.2.1", "deviceControl"),
            ("27.3\n", "override"),
            ("27.10", "override"),
            ("", "privacy"),
            ("27.x", "privacy"),
        ] {
            assert_eq!(pane_for_version(version), expected, "{version}");
        }
    }
}
