//! A stderr logger selected by `PHOTOCRAFT_LOG`.
//!
//! An Aurora device has no debugger and no `journalctl` from an SSH session, so a start-up failure
//! leaves only what the process printed. The desktop application has its own logging module; this
//! shell has no tracing stack of its own, and adding one for the device is what this file avoids.
//!
//! `PHOTOCRAFT_LOG` takes a level (`error`, `warn`, `info`, `debug`, `trace`, `off`); anything else,
//! including an unset variable, keeps the log off and costs nothing. `log` is the level wgpu, winit's
//! GL stack and the application use.

use std::io::Write;

use log::{LevelFilter, Log, Metadata, Record};

/// The single logger installed for the process.
struct Stderr;

static LOGGER: Stderr = Stderr;

impl Log for Stderr {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }

        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{} {}: {}", record.level(), record.target(), record.args());
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
    }
}

/// Install the logger when `PHOTOCRAFT_LOG` names a level.
pub fn init_from_env() {
    let Some(level) = std::env::var("PHOTOCRAFT_LOG").ok().and_then(|spec| parse_level(&spec)) else {
        return;
    };

    // A logger can be installed once; a second call is a harmless no-op for the tests that call
    // this module more than once.
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(level);
    }
}

/// The level a `PHOTOCRAFT_LOG` value names, or `None` for an unknown one.
fn parse_level(spec: &str) -> Option<LevelFilter> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "off" => Some(LevelFilter::Off),
        "error" => Some(LevelFilter::Error),
        "warn" | "warning" => Some(LevelFilter::Warn),
        "info" => Some(LevelFilter::Info),
        "debug" => Some(LevelFilter::Debug),
        "trace" => Some(LevelFilter::Trace),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_read_case_insensitively_and_unknown_values_stay_off() {
        assert_eq!(parse_level("DEBUG"), Some(LevelFilter::Debug));
        assert_eq!(parse_level(" warn "), Some(LevelFilter::Warn));
        assert_eq!(parse_level("off"), Some(LevelFilter::Off));
        assert_eq!(parse_level("everything"), None);
        assert_eq!(parse_level(""), None);
    }
}
