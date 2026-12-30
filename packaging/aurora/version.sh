#!/usr/bin/env bash
# Print the Aurora package version: <workspace version>-<Aurora release>.
#
# Thin wrapper around auroracraft/scripts/aurora-version.sh. The base version
# comes from [workspace.package] in the root Cargo.toml; the Aurora release
# number from packaging/aurora/RELEASE. AURORA_RELEASE overrides the release,
# AURORA_VERSION overrides the complete version. Set AURORACRAFT_DIR if the SDK
# checkout is not the sibling ../auroracraft.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"
sdk_dir="${AURORACRAFT_DIR:-$repo_root/../auroracraft}"

[[ -x "$sdk_dir/scripts/aurora-version.sh" ]] ||
    { printf 'error: auroracraft SDK not found at %s (set AURORACRAFT_DIR)\n' "$sdk_dir" >&2; exit 1; }

exec "$sdk_dir/scripts/aurora-version.sh" --config "$script_dir/photocraft-aurora.conf" "$@"
