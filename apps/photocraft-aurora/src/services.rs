//! The editor services Aurora has so far.
//!
//! The desktop shell fills [`Services`] with native file dialogs, a settings store, the clipboard
//! image bridge and the automation authorities. The tablet has none of those yet (M3), but the
//! editor cannot open or save a document without `import`, `export` and `write`: the whole suite
//! chooses codecs through them. This module wires exactly those, so `PHOTOCRAFT_OPEN` and File ›
//! Save work; an Open dialog still does nothing until the Aurora file service lands.

use std::path::Path;

use photocraft_doc::Document;
use photocraft_ui_egui::{ExportSettings, FileStamp, Services};

/// The services the Aurora editor can answer today.
pub fn native() -> Services {
    Services {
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
        ..Default::default()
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
