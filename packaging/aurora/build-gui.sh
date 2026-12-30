#!/usr/bin/env bash
# Build the PhotoCraft GUI (photocraft-aurora) and package it as an Aurora RPM.
#
# Usage: ./build-gui.sh [armv7hl|aarch64]
#
# Thin product wrapper around auroracraft/scripts/build-aurora.sh; the package
# identity, assets and default chroot live in packaging/aurora/photocraft-aurora.conf.
# The cross images and linker settings are fixed in packaging/aurora/cross-*.toml
# and the SDK script; see packaging/aurora/README.md for prerequisites, signing,
# validation and device-install verification. Set AURORACRAFT_DIR if the SDK
# checkout is not the sibling ../auroracraft.
#
# Environment:
#   AURORA_RELEASE=...  override the Aurora release number from packaging/aurora/RELEASE
#   AURORA_VERSION=...  override the complete version (<version>-<release>)
#   AURORA_RPM_CHROOT=  Aurora x86_64 target rootfs (rpm 4.16); default:
#                       $HOME/AuroraPlatformSDK/targets/AuroraOS-5.2.1.110-base-x86_64
#   AURORA_PSDK=...     Platform SDK root (default: $HOME/AuroraPlatformSDK/sdks/aurora_psdk)
#   AURORA_SIGN=1       sign the RPM (requires AURORA_KEY and AURORA_CERT)
#   AURORA_KEY=...      signing key (PEM), never committed
#   AURORA_CERT=...     signing certificate (PEM), never committed
#   AURORA_VALIDATE=1   run rpm-validator -p regular on the RPM
#   AURORACRAFT_DIR=... auroracraft SDK checkout (default ../auroracraft)
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"
sdk_dir="${AURORACRAFT_DIR:-$repo_root/../auroracraft}"

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
    cat <<'EOF'
Usage: ./build-gui.sh [armv7hl|aarch64]

  armv7hl  Aurora 5.1/armv7 devices; target armv7-unknown-linux-gnueabihf
  aarch64  Aurora 64-bit devices;   target aarch64-unknown-linux-gnu

Environment:
  AURORA_RELEASE      override the Aurora release number from packaging/aurora/RELEASE
  AURORA_VERSION      override the complete version (<version>-<release>)
  AURORA_RPM_CHROOT   Aurora x86_64 rootfs with rpm 4.16 (default SDK AuroraOS-5.2.1.110-base-x86_64)
  AURORA_PSDK         Platform SDK root (default $HOME/AuroraPlatformSDK/sdks/aurora_psdk)
  AURORA_SIGN=1       sign the RPM with AURORA_KEY and AURORA_CERT
  AURORA_KEY          signing key (PEM), never committed
  AURORA_CERT         signing certificate (PEM), never committed
  AURORA_VALIDATE=1   run rpm-validator -p regular
  AURORACRAFT_DIR     auroracraft SDK checkout (default ../auroracraft)

Output: packaging/aurora/build/ru.lifeteo.photocraft-<version>-<release>.<arch>.rpm
EOF
    exit 0
fi

[[ -x "$sdk_dir/scripts/build-aurora.sh" ]] ||
    { printf 'error: auroracraft SDK not found at %s (set AURORACRAFT_DIR)\n' "$sdk_dir" >&2; exit 1; }

exec "$sdk_dir/scripts/build-aurora.sh" --config "$script_dir/photocraft-aurora.conf" "$@"
