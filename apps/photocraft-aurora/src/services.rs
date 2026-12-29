//! The editor services Aurora has so far.
//!
//! The desktop shell fills [`Services`] with native file dialogs, a settings store, the clipboard
//! image bridge and the automation authorities. The tablet has no native file panel or portal, so
//! the file picks use craft's in-app chooser, starting in `~/Pictures`; preferences are stored
//! under the app's data folder. The clipboard and automation authorities still await M3.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::host::{FileError, Files, PendingPick, PickId, PickRequest, Picked, WriteIntent};
use egui::Context;
use photocraft_doc::Document;
use photocraft_engine::prefs::UiFontSize;
use photocraft_ui_egui::{ExportSettings, FileStamp, Services};

/// Marks that the Aurora build's larger default UI font has been applied to an existing settings
/// file, so a later choice of Small in Preferences is kept across launches.
const UI_FONT_DEFAULT_MARKER: &str = "aurora-ui-font-default-v1";

/// The services the Aurora editor can answer today.
pub fn native(ctx: &Context, data_dir: &Path) -> Services {
    let repaint = ctx.clone();
    let wake = craft::host::Wake::new(move || repaint.request_repaint());
    let (service, panels) = craft::dialogs::service::FileService::new(wake);
    let files: Arc<dyn Files> = Arc::new(AuroraFiles { inner: Arc::new(service), start_dir: pictures_dir() });
    Services {
        files: Some(files),
        file_panels: Some(panels),
        settings: Some(settings_store(data_dir)),
        import: Some(Box::new(|name, bytes, options| {
            photocraft_io::import_with_options(name, bytes, options).map(|result| (result.document, result.warnings)).map_err(|error| error.to_string())
        })),
        export: Some(Box::new(|document: &Document, path: &str, settings: &ExportSettings| {
            photocraft_io::export(document, path, &settings.io_options()).map(|result| (result.bytes, result.warnings)).map_err(|error| error.to_string())
        })),
        write: Some(Box::new(|path: &str, bytes: &[u8]| write_atomic(Path::new(path), bytes))),
        file_stamp: Some(Box::new(|path: &str| {
            let metadata = std::fs::metadata(path).ok()?;
            Some(FileStamp { len: metadata.len(), modified: metadata.modified().ok() })
        })),
        same_file: Some(Box::new(|first: &str, second: &str| same_entry(Path::new(first), Path::new(second)))),
        // Aurora's session is Wayland; the notices use this to word clipboard advice.
        is_wayland: true,
        // Aurora's launcher owns the window, so the title bar has no caption buttons.
        hide_caption_buttons: true,
        ..Default::default()
    }
}

/// The preferences store in `data_dir`, so the interface and editing settings survive a restart.
/// A tablet's 1x scale makes the desktop default font too small, so the first launch after this
/// default lands moves the old Small default to ExtraLarge once; a later explicit Small is kept.
fn settings_store(data_dir: &Path) -> (craft::settings::SettingsStore<photocraft_engine::prefs::SavedPrefs>, craft::settings::LoadReport) {
    let (mut store, report) = craft::settings::SettingsStore::open_with(photocraft_engine::prefs::store_options(Some(data_dir)));
    let marker = data_dir.join(UI_FONT_DEFAULT_MARKER);
    if !marker.exists() {
        let before = store.get().prefs.interface.ui_font_size;
        let after = migrated_font_size(before);
        if after != before {
            store.update(|saved| saved.prefs.interface.ui_font_size = after);
        }
        let _ = std::fs::write(marker, "1\n");
    }
    (store, report)
}

/// The Aurora default font for a settings file that predates it.
fn migrated_font_size(current: UiFontSize) -> UiFontSize {
    if current == UiFontSize::Small { UiFontSize::ExtraLarge } else { current }
}

/// The folder the file chooser starts in: `~/Pictures` when it exists, else the home folder.
fn pictures_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|value| !value.is_empty()).map(PathBuf::from);
    resolve_start_dir(home, |path| path.is_dir())
}

/// [`pictures_dir`] without reading the environment or the disk.
fn resolve_start_dir(home: Option<PathBuf>, is_dir: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let home = home?;
    let pictures = home.join("Pictures");
    Some(if is_dir(&pictures) { pictures } else { home })
}

/// Forces craft's in-app chooser on every pick (Aurora has no portal or GTK panel) and gives a
/// first pick the app's start folder, while keeping an explicit or remembered folder.
fn prepare_request(mut request: PickRequest, start_dir: Option<&Path>) -> PickRequest {
    request.fallback = true;
    if request.directory.is_none() && request.default_directory.is_none() {
        request.default_directory = start_dir.map(Path::to_path_buf);
    }
    request
}

/// The file service for Aurora: [`FileService`](craft::dialogs::service::FileService) with the
/// in-app chooser forced and a Pictures start folder.
struct AuroraFiles {
    inner: Arc<craft::dialogs::service::FileService>,
    start_dir: Option<PathBuf>,
}

impl Files for AuroraFiles {
    fn pick(&self, request: PickRequest) -> PickId {
        self.inner.pick(prepare_request(request, self.start_dir.as_deref()))
    }

    fn take_answer(&self, id: PickId) -> Option<Picked> {
        self.inner.take_answer(id)
    }

    fn forget(&self, id: PickId) {
        self.inner.forget(id)
    }

    fn pending_pick(&self) -> Option<PendingPick> {
        self.inner.pending_pick()
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, FileError> {
        self.inner.read(path)
    }

    fn write(&self, path: &Path, bytes: &[u8], intent: WriteIntent) -> Result<bool, FileError> {
        self.inner.write(path, bytes, intent)
    }

    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }

    fn last_folder(&self, purpose: &str) -> Option<PathBuf> {
        self.inner.last_folder(purpose)
    }

    fn save(&self, request: PickRequest, bytes: Vec<u8>) -> PickId {
        self.inner.save(prepare_request(request, self.start_dir.as_deref()), bytes)
    }

    fn can_pick(&self) -> bool {
        self.inner.can_pick()
    }

    fn browser_saves(&self) -> bool {
        self.inner.browser_saves()
    }

    fn answer_next(&self, picked: Picked) -> Result<(), FileError> {
        self.inner.answer_next(picked)
    }
}

/// Replace `path` through a sibling temporary file, so a failed write leaves the old file whole.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().and_then(|name| name.to_str()).ok_or_else(|| format!("`{}` has no file name", path.display()))?;
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty());
    let temporary = folder.unwrap_or_else(|| Path::new(".")).join(format!(".{name}.photocraft-tmp"));

    std::fs::write(&temporary, bytes).map_err(|error| format!("`{}` could not be written: {error}", temporary.display()))?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        format!("`{}` could not be replaced: {error}", path.display())
    })
}

/// Whether two paths name one directory entry. A hard link is another entry.
fn same_entry(first: &Path, second: &Path) -> bool {
    match (std::fs::canonicalize(first), std::fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => first == second,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::host::PickKind;

    #[test]
    fn pictures_starts_in_pictures_when_it_exists_and_else_in_home() {
        let home = PathBuf::from("/home/me");
        assert_eq!(resolve_start_dir(Some(home.clone()), |path| path.ends_with("Pictures")), Some(home.join("Pictures")));
        assert_eq!(resolve_start_dir(Some(home.clone()), |_| false), Some(home));
        assert_eq!(resolve_start_dir(None, |_| true), None);
    }

    #[test]
    fn the_aurora_default_only_replaces_the_old_small_default() {
        assert_eq!(migrated_font_size(UiFontSize::Small), UiFontSize::ExtraLarge);
        for size in [UiFontSize::Tiny, UiFontSize::Medium, UiFontSize::Large, UiFontSize::ExtraLarge, UiFontSize::ExtraExtraLarge] {
            assert_eq!(migrated_font_size(size), size);
        }
    }

    #[test]
    fn the_aurora_chooser_is_forced_and_keeps_an_explicit_folder() {
        let start = Path::new("/home/me/Pictures");
        let prepared = prepare_request(PickRequest::open("document"), Some(start));
        assert!(prepared.fallback);
        assert_eq!(prepared.default_directory.as_deref(), Some(start));

        let explicit = prepare_request(PickRequest::save("document").directory("/tmp/out"), Some(start));
        assert!(explicit.fallback);
        assert_eq!(explicit.directory.as_deref(), Some(Path::new("/tmp/out")));
        assert_eq!(explicit.default_directory, None);

        let remembered = prepare_request(PickRequest::new(PickKind::Folder, "folder").default_directory("/last"), Some(start));
        assert_eq!(remembered.default_directory.as_deref(), Some(Path::new("/last")));
    }
}
