//! What the Aurora build has to know about the device it runs on.
//!
//! Three questions, each answered without adding a dependency: which OS this is, where the
//! settings and cache folders go ([`dirs`]), which system libraries the window needs
//! ([`preflight`]), and how to see the log of a failed start ([`logging`]).

pub mod dirs;
pub mod logging;
pub mod preflight;

/// The release file a stock Linux system has.
const OS_RELEASE: &str = "/etc/os-release";

/// The file Aurora OS adds of its own.
const AURORA_RELEASE: &str = "/etc/aurora-release";

/// Whether this is Aurora OS.
///
/// `--diagnostics` and the GL-only wgpu instance both depend on the answer, so a system whose
/// release files are unreadable is treated as not-Aurora: that costs a desktop host nothing and
/// keeps a device with broken `/etc` from being forced into a backend it may not have.
pub fn is_aurora() -> bool {
    std::path::Path::new(AURORA_RELEASE).exists() || read(OS_RELEASE).is_some_and(|text| names_aurora(&text))
}

/// The `NAME` from `/etc/os-release`, for `--diagnostics`: on a device, which build is installed is
/// the first thing to know.
pub fn os_release_name() -> Option<String> {
    os_release_field(&read(OS_RELEASE)?, "NAME")
}

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// `/etc/os-release` names Aurora OS. Both keys are checked because the device's file may carry
/// the vendor name in `NAME` (`NAME="Aurora OS"`) or the short id in `ID`.
fn names_aurora(text: &str) -> bool {
    os_release_field(text, "ID").is_some_and(|id| id.eq_ignore_ascii_case("aurora"))
        || os_release_field(text, "NAME").is_some_and(|name| name.to_ascii_lowercase().contains("aurora"))
}

/// The value of `key` in `os-release` text, with the optional shell quoting removed.
fn os_release_field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (name, value) = line.trim().split_once('=')?;
        (name.trim() == key).then(|| value.trim().trim_matches(['"', '\'']).to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aurora_is_recognised_by_either_key() {
        assert!(names_aurora("NAME=\"Aurora OS\"\nID=aurora\n"));
        assert!(names_aurora("NAME=Aurora\n"));
        // Case is the file's, not ours.
        assert!(names_aurora("NAME=\"aurora os\"\nID=AURORA\n"));
        assert!(!names_aurora("NAME=\"Ubuntu\"\nID=ubuntu\n"));
        // A key we don't judge must not be read as a match.
        assert!(!names_aurora("PRETTY_NAME=\"Aurora OS\"\n"));
    }

    #[test]
    fn fields_are_read_without_their_quotes() {
        let text = "NAME=\"Aurora OS\"\nID=aurora\n";
        assert_eq!(os_release_field(text, "NAME").as_deref(), Some("Aurora OS"));
        assert_eq!(os_release_field(text, "ID").as_deref(), Some("aurora"));
        assert_eq!(os_release_field(text, "MISSING"), None);
    }
}
