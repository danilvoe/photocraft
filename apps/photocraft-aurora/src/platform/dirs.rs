//! Where this build keeps its settings and its cache.
//!
//! Aurora OS gives an app a shared, persistent tree under `/srv/shared` that survives an OS update,
//! and that is where a tablet's documents and preferences belong: the device's `$HOME` can be
//! reset with the image. Everywhere else — a desktop host for testing, or a device whose shared
//! tree can't be written — the XDG folders apply, so one binary serves both.

use std::path::{Path, PathBuf};

use super::is_aurora;

/// The reverse-DNS vendor id, the same one the app id carries (`ai.storyteller.photocraft`).
pub const ORG: &str = "ai.storyteller";

/// The app's folder name under [`ORG`].
pub const APP: &str = "photocraft";

/// The folders this launch uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub data: PathBuf,
    pub cache: PathBuf,
}

/// Decide the folders without reading the environment or the disk: `var` names an environment
/// variable, `aurora` says whether this is Aurora OS, and `can_create` reports whether a folder can
/// be made (the real call is `create_dir_all`; a test passes a plain answer).
///
/// The shared Aurora folders win only when they can be made; otherwise the XDG ones are used, which
/// is what makes the same binary a useful desktop build.
pub fn resolve(var: impl Fn(&str) -> Option<String>, aurora: bool, can_create: impl Fn(&Path) -> bool) -> Dirs {
    let shared = shared_root();
    let data = shared.join("data");
    let cache = shared.join("cache");
    if aurora && can_create(&data) && can_create(&cache) {
        return Dirs { data, cache };
    }
    Dirs { data: xdg(&var, "XDG_DATA_HOME", &[".local", "share"]), cache: xdg(&var, "XDG_CACHE_HOME", &[".cache"]) }
}

/// The folders this launch uses, with the shared ones made when they can be.
pub fn current() -> Dirs {
    resolve(|name| std::env::var(name).ok(), is_aurora(), |dir| std::fs::create_dir_all(dir).is_ok())
}

/// The settings folder, created if it can be. A folder that can't be made is left to whatever
/// writes into it, which reports its own failure in the window: refusing to start over a settings
/// folder would lose the person's work for nothing.
pub fn data_dir() -> PathBuf {
    ensure(current().data)
}

/// The cache folder, created if it can be.
pub fn cache_dir() -> PathBuf {
    ensure(current().cache)
}

fn ensure(dir: PathBuf) -> PathBuf {
    if let Err(error) = std::fs::create_dir_all(&dir) {
        log::warn!("can't create {}: {error}", dir.display());
    }
    dir
}

/// `/srv/shared/ai.storyteller/photocraft`, built from the constants so it can't drift from the app
/// id.
fn shared_root() -> PathBuf {
    Path::new("/srv/shared").join(ORG).join(APP)
}

/// `$XDG_DATA_HOME/photocraft`, or `$HOME/.local/share/photocraft` (`$XDG_CACHE_HOME` and
/// `$HOME/.cache` for the cache). Without a base at all the folder stays relative to the working
/// directory; the window still opens and the settings store says where its files went.
fn xdg(var: &impl Fn(&str) -> Option<String>, key: &str, home_parts: &[&str]) -> PathBuf {
    if let Some(base) = var(key).filter(|value| !value.is_empty()) {
        return Path::new(&base).join(APP);
    }
    let Some(home) = var("HOME").filter(|value| !value.is_empty()) else { return PathBuf::from(APP) };
    let mut dir = PathBuf::from(home);
    dir.extend(home_parts);
    dir.join(APP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned())
    }

    fn path(value: &str) -> PathBuf {
        PathBuf::from(value)
    }

    #[test]
    fn aurora_uses_the_shared_tree() {
        let dirs = resolve(env(&[("HOME", "/home/me")]), true, |_| true);
        assert_eq!(dirs.data, path("/srv/shared/ai.storyteller/photocraft/data"));
        assert_eq!(dirs.cache, path("/srv/shared/ai.storyteller/photocraft/cache"));
    }

    #[test]
    fn a_shared_tree_that_cannot_be_made_falls_back_to_xdg() {
        let dirs = resolve(env(&[("XDG_DATA_HOME", "/data"), ("XDG_CACHE_HOME", "/cache")]), true, |_| false);
        assert_eq!(dirs.data, path("/data/photocraft"));
        assert_eq!(dirs.cache, path("/cache/photocraft"));
    }

    #[test]
    fn a_desktop_host_uses_xdg_even_when_the_shared_tree_would_be_writable() {
        let dirs = resolve(env(&[("XDG_DATA_HOME", "/data"), ("XDG_CACHE_HOME", "/cache")]), false, |_| true);
        assert_eq!(dirs.data, path("/data/photocraft"));
        assert_eq!(dirs.cache, path("/cache/photocraft"));
    }

    #[test]
    fn home_stands_in_for_an_unset_or_empty_xdg_variable() {
        let dirs = resolve(env(&[("HOME", "/home/me"), ("XDG_DATA_HOME", "")]), false, |_| false);
        assert_eq!(dirs.data, path("/home/me/.local/share/photocraft"));
        assert_eq!(dirs.cache, path("/home/me/.cache/photocraft"));
    }
}
