//! The system libraries the window needs, checked before the window is attempted.
//!
//! winit and wgpu `dlopen` the windowing and GPU libraries, and some of the crates behind them
//! panic (or abort) when one is missing. An Aurora device has neither gdb nor a journal to read
//! afterwards, so the shell names the libraries and exits instead of dying inside the driver.
//!
//! `PHOTOCRAFT_SKIP_LIB_CHECK=1` starts anyway, as the desktop app's check allows: a device that
//! finds its libraries elsewhere must not be locked out of its own editor.

use std::path::PathBuf;

/// The sonames the GL-only window needs, in the order a message names them.
///
/// EGL and GLESv2 are the wgpu GL backend on Aurora 5.1 (no Vulkan); `libwayland-client` is the
/// display connection winit opens.
pub const REQUIRED: &[&str] = &["libEGL.so.1", "libGLESv2.so.2", "libwayland-client.so.0"];

/// The sonames of [`REQUIRED`] that `available` says are not there, in [`REQUIRED`]'s order. An
/// empty list means the window can start.
pub fn missing(available: impl Fn(&str) -> bool) -> Vec<String> {
    REQUIRED.iter().filter(|name| !available(name)).map(|name| (*name).to_owned()).collect()
}

/// [`missing`] against this system's library directories.
pub fn missing_here() -> Vec<String> {
    let dirs = search_dirs();
    missing(|name| dirs.iter().any(|dir| dir.join(name).exists()))
}

/// The check the launch runs: `Err` carries the message to print before exiting non-zero.
pub fn check() -> Result<(), String> {
    if std::env::var("PHOTOCRAFT_SKIP_LIB_CHECK").is_ok_and(|value| !value.is_empty() && value != "0") {
        return Ok(());
    }
    let missing = missing_here();
    if missing.is_empty() { Ok(()) } else { Err(message(&missing)) }
}

/// Where the dynamic loader may find a soname: `LD_LIBRARY_PATH` first, then the system directories
/// of a glibc host and the vendor ones a device or an Android-derived image uses. No `ldconfig`
/// and no `dlopen`: the answer has to be available to a program that cannot use either safely.
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var("LD_LIBRARY_PATH")
        .ok()
        .filter(|value| !value.is_empty())
        .into_iter()
        .flat_map(|value| value.split([':', ';']).map(|dir| PathBuf::from(if dir.is_empty() { "." } else { dir })).collect::<Vec<_>>())
        .collect();
    for dir in [
        "/usr/lib",
        "/usr/lib/arm-linux-gnueabihf",
        "/lib",
        "/lib/arm-linux-gnueabihf",
        // Desktop hosts keep EGL and the rest in a multiarch folder; without these a host test
        // would report libraries the system has as missing.
        "/usr/lib/x86_64-linux-gnu",
        "/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/lib/aarch64-linux-gnu",
        "/usr/lib64",
        "/lib64",
        "/vendor/lib/egl",
        "/vendor/lib",
    ] {
        dirs.push(PathBuf::from(dir));
    }
    dirs
}

fn message(missing: &[String]) -> String {
    format!(
        "missing system libraries: {}\n\
         The window needs them: EGL and GLESv2 for the GL renderer, wayland-client for the display. \
         Install the packages that provide them, or set PHOTOCRAFT_SKIP_LIB_CHECK=1 to start anyway.",
        missing.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_missing_when_every_library_is_there() {
        assert!(missing(|_| true).is_empty());
    }

    #[test]
    fn only_the_absent_libraries_are_named() {
        let absent = missing(|name| name == "libEGL.so.1");
        assert_eq!(absent, ["libGLESv2.so.2", "libwayland-client.so.0"]);
        assert_eq!(missing(|_| false).len(), REQUIRED.len());
    }

    #[test]
    fn the_message_names_every_missing_library_and_the_way_past_the_check() {
        let text = message(&["libEGL.so.1".to_owned(), "libwayland-client.so.0".to_owned()]);
        assert!(text.contains("libEGL.so.1"));
        assert!(text.contains("libwayland-client.so.0"));
        assert!(text.contains("PHOTOCRAFT_SKIP_LIB_CHECK=1"));
    }
}
