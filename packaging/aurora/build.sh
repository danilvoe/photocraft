#!/usr/bin/env bash
# Build the headless PhotoCraft CLI for Aurora OS and package it as an RPM.
#
# Usage: ./build.sh [armv7hl|aarch64|x86_64]
#
# Thin product wrapper around auroracraft/scripts/build-aurora.sh; the package
# identity and assets live in packaging/aurora/photocraft-cli.conf. Set
# AURORACRAFT_DIR if the SDK checkout is not the sibling ../auroracraft.
#
# Environment:
#   AURORA_RELEASE=...  override the Aurora release number from packaging/aurora/RELEASE
#   AURORA_VERSION=...  override the complete version (<version>-<release>)
#   AURORA_GPU=1        keep the optional `gpu` feature (default features are off)
#   AURORA_HEIF=1       enable HEIF/HEIC support (`heif` feature)
#   AURORA_SIGN=1       sign the RPM; also needs AURORA_KEY and AURORA_CERT
#   AURORA_KEY=...      signing key file (never committed)
#   AURORA_CERT=...     signing certificate file (never committed)
#   AURORA_VALIDATE=1   run `rpm-validator -p regular` on the built RPM
#   AURORA_RPM_CHROOT=  Aurora x86_64 target rootfs (rpm 4.16); builds the
#                       package inside `chroot`. Without it a host rpmbuild
#                       makes a package for inspection only.
#   AURORA_PSDK=...     Platform SDK copy with rpmsign-external/rpm-validator
#                       and the GOST engine (default: $HOME/AuroraPlatformSDK/sdks/aurora_psdk)
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"
sdk_dir="${AURORACRAFT_DIR:-$repo_root/../auroracraft}"

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
    cat <<'EOF'
Usage: ./build.sh [armv7hl|aarch64|x86_64]

  armv7hl  Aurora 5.1 devices (default); target armv7-unknown-linux-gnueabihf
  aarch64  Aurora 64-bit devices;       target aarch64-unknown-linux-gnu
  x86_64   Aurora SDK/emulator;        target x86_64-unknown-linux-gnu

Environment:
  AURORA_RELEASE   override the Aurora release number from packaging/aurora/RELEASE
  AURORA_VERSION   override the complete version (<version>-<release>)
  AURORA_GPU=1     build with the `gpu` feature
  AURORA_HEIF=1    build with the `heif` feature
  AURORA_SIGN=1    sign the RPM (requires AURORA_KEY and AURORA_CERT)
  AURORA_KEY       signing key (PEM), never committed
  AURORA_CERT      signing certificate (PEM), never committed
  AURORA_VALIDATE=1  run `rpm-validator -p regular` on the RPM
  AURORA_RPM_CHROOT  Aurora x86_64 target rootfs with rpm 4.16 (chroot build,
                     needed for a package the Aurora signer/validator accept)
  AURORA_PSDK      Platform SDK root (default $HOME/AuroraPlatformSDK/sdks/aurora_psdk)
  AURORACRAFT_DIR  auroracraft SDK checkout (default ../auroracraft)

Output: packaging/aurora/build/<package>-<version>-<release>.<arch>.rpm
EOF
    exit 0
fi

[[ -x "$sdk_dir/scripts/build-aurora.sh" ]] ||
    { printf 'error: auroracraft SDK not found at %s (set AURORACRAFT_DIR)\n' "$sdk_dir" >&2; exit 1; }

features=()
if [[ "${AURORA_GPU:-0}" == "1" ]]; then
    features+=(gpu)
fi
if [[ "${AURORA_HEIF:-0}" == "1" ]]; then
    features+=(heif)
fi
args=(--config "$script_dir/photocraft-cli.conf")
if [[ ${#features[@]} -gt 0 ]]; then
    joined_features="$(IFS=,; printf '%s' "${features[*]}")"
    args+=(--features "$joined_features")
fi

exec "$sdk_dir/scripts/build-aurora.sh" "${args[@]}" "$@"
