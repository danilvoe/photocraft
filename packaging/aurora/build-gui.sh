#!/usr/bin/env bash
# Build the PhotoCraft GUI (photocraft-aurora) and package it as an Aurora RPM.
#
# Usage: ./build-gui.sh [armv7hl|aarch64]
#
# The cross images and linker settings are fixed in packaging/aurora/cross-*.toml
# and below; do not guess them. See packaging/aurora/README.md for prerequisites,
# signing, validation and device-install verification.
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
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

usage() {
    cat <<'USAGE'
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

Output: packaging/aurora/build/ru.lifeteo.photocraft-<version>-<release>.<arch>.rpm
USAGE
}

[[ $# -le 1 ]] || { usage >&2; exit 2; }

arch="${1:-armv7hl}"
case "$arch" in
    armv7hl)
        rust_target="armv7-unknown-linux-gnueabihf"
        linker_var="CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER"
        linker="arm-linux-gnueabihf-gcc-12"
        cross_config="$script_dir/cross-armv7hl.toml"
        ;;
    aarch64)
        rust_target="aarch64-unknown-linux-gnu"
        linker_var="CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER"
        linker="aarch64-linux-gnu-gcc-12"
        cross_config="$script_dir/cross-aarch64.toml"
        ;;
    -h | --help)
        usage
        exit 0
        ;;
    *)
        usage >&2
        die "unknown target '$arch' (expected armv7hl or aarch64)"
        ;;
esac

command -v cross >/dev/null 2>&1 || die "cross is not on PATH (cargo install cross)"
[[ -f "$cross_config" ]] || die "missing cross config: $cross_config"

full_version="$("$script_dir/version.sh")"
version="${full_version%-*}"
release="${full_version##*-}"
printf '==> PhotoCraft GUI Aurora %s (%s)\n' "$full_version" "$arch"

chroot_root="${AURORA_RPM_CHROOT:-$HOME/AuroraPlatformSDK/targets/AuroraOS-5.2.1.110-base-x86_64}"
[[ -x "$chroot_root/usr/bin/rpmbuild" ]] ||
    die "AURORA_RPM_CHROOT=$chroot_root has no /usr/bin/rpmbuild"

run=()
if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
    command -v sudo >/dev/null 2>&1 || die "building the RPM in the Aurora chroot needs root or sudo"
    run=(sudo)
fi

printf '==> cross build -p photocraft-aurora --release --target %s --locked\n' "$rust_target"
(
    cd -- "$repo_root"
    CROSS_CONFIG="$cross_config" \
    PHOTOCRAFT_OVERRIDE_VERSION="$full_version" \
        env "$linker_var=$linker" \
        cross build -p photocraft-aurora --release --target "$rust_target" --locked
)

binary="$repo_root/target/$rust_target/release/photocraft-aurora"
[[ -f "$binary" ]] || die "cross finished but $binary is missing"

build_dir="$script_dir/build"
stage="$(mktemp -d "${TMPDIR:-/tmp}/photocraft-gui-stage.XXXXXX")"
chroot_top=""
cleanup() {
    local status=$?
    rm -rf -- "$stage"
    if [[ -n "$chroot_top" ]]; then
        "${run[@]}" rm -rf -- "$chroot_root$chroot_top" || true
    fi
    return "$status"
}
trap cleanup EXIT

install -Dm755 -- "$binary" "$stage/photocraft-aurora"
chroot_top="/tmp/photocraft-rpm-gui-$$"
"${run[@]}" mkdir -p -- "$chroot_root$chroot_top"/{BUILD,RPMS,SOURCES,SPECS,BUILDROOT,STAGE}
"${run[@]}" cp -a -- "$stage/." "$chroot_root$chroot_top/STAGE/"
# The GUI spec reads the desktop file and icons from _sourcedir.
"${run[@]}" cp -a -- "$script_dir/rpm/." "$chroot_root$chroot_top/SOURCES/"
"${run[@]}" cp -- "$script_dir/rpm/ru.lifeteo.photocraft.spec" "$chroot_root$chroot_top/SPECS/"

printf '==> rpmbuild (Aurora chroot) ru.lifeteo.photocraft.spec (%s)\n' "$arch"
"${run[@]}" env AURORA_STAGE="$chroot_top/STAGE" chroot "$chroot_root" /usr/bin/rpmbuild \
    --target "$arch" \
    --define 'vendor %{nil}' \
    --define "aurora_version $version" \
    --define "aurora_release $release" \
    --define "_topdir $chroot_top" \
    -bb "$chroot_top/SPECS/ru.lifeteo.photocraft.spec"

rpm_dir="$chroot_root$chroot_top/RPMS/$arch"
rpm_src="$(find "$rpm_dir" -maxdepth 1 -name 'ru.lifeteo.photocraft-*.rpm' -print -quit)"
[[ -n "$rpm_src" ]] || die "rpmbuild produced no RPM in $rpm_dir"
mkdir -p -- "$build_dir"
artifact="$build_dir/$(basename -- "$rpm_src")"
cp -f -- "$rpm_src" "$artifact"

sdk="${AURORA_PSDK:-$HOME/AuroraPlatformSDK/sdks/aurora_psdk}"
tool_env=(
    env "LD_LIBRARY_PATH=$sdk/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    "OPENSSL_ENGINES=$sdk/usr/lib/engines-1.1"
)

if [[ "${AURORA_SIGN:-0}" == "1" ]]; then
    sign_tool="$(command -v rpmsign-external || true)"
    [[ -x "$sdk/usr/bin/rpmsign-external" ]] && sign_tool="$sdk/usr/bin/rpmsign-external"
    [[ -n "$sign_tool" ]] || die "rpmsign-external not found (set AURORA_PSDK or PATH)"
    : "${AURORA_KEY:?AURORA_SIGN=1 requires AURORA_KEY}"
    : "${AURORA_CERT:?AURORA_SIGN=1 requires AURORA_CERT}"
    printf '==> sign %s\n' "$artifact"
    "${tool_env[@]}" "$sign_tool" sign --force --key "$AURORA_KEY" --cert "$AURORA_CERT" "$artifact"
fi

if [[ "${AURORA_VALIDATE:-0}" == "1" ]]; then
    validator_tool="$(command -v rpm-validator || true)"
    [[ -x "$sdk/usr/bin/rpm-validator" ]] && validator_tool="$sdk/usr/bin/rpm-validator"
    [[ -n "$validator_tool" ]] || die "rpm-validator not found (set AURORA_PSDK or PATH)"
    printf '==> validate %s\n' "$artifact"
    "${tool_env[@]}" "$validator_tool" -p regular "$artifact"
fi

printf '\nRPM: %s\n' "$artifact"
