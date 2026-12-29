#!/usr/bin/env bash
# Print the Aurora package version: <workspace version>-<Aurora release>.
#
# The base version comes from [workspace.package] in the root Cargo.toml; the
# Aurora release number from packaging/aurora/RELEASE and becomes the RPM
# Release field. AURORA_RELEASE overrides the release number, AURORA_VERSION
# overrides the complete version (for local or backport builds).
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

if [[ -n "${AURORA_VERSION:-}" ]]; then
    version="$AURORA_VERSION"
else
    base="$(awk '
        /^\[workspace\.package\]/ { in_section = 1; next }
        /^\[/ { in_section = 0 }
        in_section && /^version = "/ {
            gsub(/^version = "|"$/, "")
            print
            exit
        }
    ' "$repo_root/Cargo.toml")"
    [[ "$base" =~ ^[0-9]+(\.[0-9]+)+$ ]] || die "cannot read a numeric workspace version (got '$base')"

    if [[ -n "${AURORA_RELEASE:-}" ]]; then
        release="$AURORA_RELEASE"
    else
        release="$(tr -d '[:space:]' < "$script_dir/RELEASE")"
    fi
    [[ "$release" =~ ^[1-9][0-9]*$ ]] || die "Aurora release must be a positive integer (got '$release')"
    version="$base-$release"
fi

[[ "$version" =~ ^[0-9]+(\.[0-9]+)+-[1-9][0-9]*$ ]] || die "cannot read a numeric Aurora version (got '$version')"
printf '%s\n' "$version"
