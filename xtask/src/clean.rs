//! Remove generated build artifacts (`cargo xtask clean [--dry-run]`).

use std::path::Path;

/// Generated directories under the workspace root. Corpus, logs and local clones are user data
/// and stay out of this list.
const ARTIFACTS: &[&str] = &["target", "dist", "book/output", "packaging/aurora/build"];

pub fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    let dry_run = match args {
        [] => false,
        ["--dry-run"] => true,
        _ => return Err("usage: cargo xtask clean [--dry-run]".into()),
    };
    let mut total = 0u64;
    let mut removed = 0usize;
    for rel in ARTIFACTS {
        let path = root.join(rel);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let bytes = size(&path, &meta).map_err(|e| format!("{}: {e}", path.display()))?;
        if dry_run {
            println!("would remove {rel} ({})", human_bytes(bytes));
        } else {
            remove(&path, &meta).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("removed {rel} ({})", human_bytes(bytes));
        }
        total += bytes;
        removed += 1;
    }
    let noun = if removed == 1 { "directory" } else { "directories" };
    let verb = if dry_run { "would free" } else { "freed" };
    println!("{removed} artifact {noun} {verb} {}.", human_bytes(total));
    Ok(())
}

fn size(path: &Path, meta: &std::fs::Metadata) -> std::io::Result<u64> {
    if !meta.is_dir() {
        return Ok(meta.len());
    }
    let mut total = 0u64;
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let child = entry.path();
        let child_meta = std::fs::symlink_metadata(&child)?;
        total = total.saturating_add(size(&child, &child_meta)?);
    }
    Ok(total)
}

fn remove(path: &Path, meta: &std::fs::Metadata) -> std::io::Result<()> {
    if meta.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS.get(unit).copied().unwrap_or("B")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(root: &Path, rel: &str, bytes: usize) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create fixtures");
        }
        std::fs::write(path, vec![0u8; bytes]).expect("write fixture");
    }

    #[test]
    fn removes_generated_dirs_and_keeps_source_and_review_data() {
        let root = tempfile::tempdir().expect("tempdir");
        for rel in [
            "target/debug/tool",
            "dist/site.js",
            "book/output/index.html",
            "packaging/aurora/build/pkg.rpm",
            "book/src/keep.md",
            "corpus/keep.psd",
            "packaging/aurora/README.md",
        ] {
            touch(root.path(), rel, 16);
        }

        run(root.path(), &[]).expect("clean");

        for gone in ["target", "dist", "book/output", "packaging/aurora/build"] {
            assert!(!root.path().join(gone).exists(), "{gone} should be removed");
        }
        for kept in ["book/src/keep.md", "corpus/keep.psd", "packaging/aurora/README.md"] {
            assert!(root.path().join(kept).is_file(), "{kept} should stay");
        }
    }

    #[test]
    fn dry_run_leaves_artifacts_in_place() {
        let root = tempfile::tempdir().expect("tempdir");
        touch(root.path(), "target/debug/tool", 16);

        run(root.path(), &["--dry-run"]).expect("dry run");

        assert!(root.path().join("target/debug/tool").is_file());
        assert!(run(root.path(), &["--bogus"]).is_err());
    }
}
