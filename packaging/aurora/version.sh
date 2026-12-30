#!/usr/bin/env bash
# Print the Aurora package version: <workspace version>-<Aurora release>.
#
# Thin wrapper around auroracraft/scripts/aurora-version.sh. The base version
# comes from [workspace.package] in the root Cargo.toml; the Aurora release
# number from packaging/aurora/RELEASE. AURORA_RELEASE overrides the release,
# AURORA_VERSION overrides the complete version. The SDK checkout is resolved
# by sdk-root.sh (Cargo.toml rev pin, sibling checkout or cache).
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
sdk_dir="$("$script_dir/sdk-root.sh")"

exec "$sdk_dir/scripts/aurora-version.sh" --config "$script_dir/photocraft-aurora.conf" "$@"
