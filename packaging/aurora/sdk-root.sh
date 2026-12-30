#!/usr/bin/env bash
# Print the auroracraft SDK checkout used by the packaging wrappers.
#
# The crate dependency and the packaging scripts must come from the same SDK
# revision. The pin is read from the `aurora-platform` line in the root
# Cargo.toml:
#   - AURORACRAFT_DIR overrides the lookup for local SDK development;
#   - a sibling ../auroracraft checkout is used when present (and a note is
#     printed if its HEAD differs from the pin);
#   - otherwise the pinned revision is fetched once into
#     ${XDG_CACHE_HOME:-~/.cache}/auroracraft/<rev>.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

require_scripts() {
    local dir="$1"
    [[ -x "$dir/scripts/build-aurora.sh" && -x "$dir/scripts/aurora-version.sh" ]] &&
        [[ -f "$dir/packaging/templates/package.spec.in" && -f "$dir/packaging/templates/package.desktop.in" ]]
}

pinned_line="$(grep -m1 '^aurora-platform = ' "$repo_root/Cargo.toml" || true)"
[[ -n "$pinned_line" ]] || die "cannot find aurora-platform in $repo_root/Cargo.toml"
sdk_url="$(printf '%s\n' "$pinned_line" | sed -n 's/.*git = "\([^"]*\)".*/\1/p')"
sdk_rev="$(printf '%s\n' "$pinned_line" | sed -n 's/.*rev = "\([0-9a-f]\{40\}\)".*/\1/p')"
[[ -n "$sdk_url" && -n "$sdk_rev" ]] || die "cannot read git URL/rev for aurora-platform from Cargo.toml"

if [[ -n "${AURORACRAFT_DIR:-}" ]]; then
    sdk_dir="$AURORACRAFT_DIR"
    require_scripts "$sdk_dir" || die "AURORACRAFT_DIR=$sdk_dir is not an auroracraft SDK checkout (missing scripts/packaging)"
    printf '%s\n' "$sdk_dir"
    exit 0
fi

sibling=""
if [[ -d "$repo_root/../auroracraft" ]]; then
    sibling="$(cd -- "$repo_root/../auroracraft" && pwd)"
fi
if [[ -n "$sibling" ]] && require_scripts "$sibling"; then
    head="$(git -C "$sibling" rev-parse HEAD 2>/dev/null || true)"
    if [[ -n "$head" && "$head" != "$sdk_rev" ]]; then
        printf 'note: using local SDK checkout %s at %s; Cargo.toml pins %s\n' "$sibling" "$head" "$sdk_rev" >&2
    fi
    printf '%s\n' "$sibling"
    exit 0
fi

cache_root="${AURORACRAFT_CACHE_DIR:-${XDG_CACHE_HOME:-${HOME:-}/.cache}/auroracraft}"
cache_dir="$cache_root/$sdk_rev"
if ! require_scripts "$cache_dir"; then
    command -v git >/dev/null 2>&1 || die "git is needed to fetch auroracraft $sdk_rev (or set AURORACRAFT_DIR)"
    rm -rf -- "$cache_dir"
    mkdir -p -- "$cache_dir"
    git -C "$cache_dir" init -q
    git -C "$cache_dir" remote add origin "$sdk_url" ||
        git -C "$cache_dir" remote set-url origin "$sdk_url"
    git -C "$cache_dir" fetch --quiet --depth 1 origin "$sdk_rev" ||
        die "cannot fetch auroracraft $sdk_rev from $sdk_url (fetch it or set AURORACRAFT_DIR)"
    git -C "$cache_dir" checkout --quiet --detach FETCH_HEAD
fi
require_scripts "$cache_dir" || die "auroracraft $sdk_rev has no packaging scripts; update the aurora-platform rev in Cargo.toml"
printf '%s\n' "$cache_dir"
