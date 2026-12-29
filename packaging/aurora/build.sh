#!/usr/bin/env bash
# Cross-build the PhotoCraft CLI for Aurora OS and pack it into an RPM.
#
# Usage: ./build.sh [armv7hl|aarch64|x86_64]
#
# Environment:
#   AURORA_RELEASE=...  override the Aurora release number from packaging/aurora/RELEASE
#   AURORA_VERSION=...  override the complete version (<version>-<release>) from Cargo.toml + RELEASE
#   AURORA_GPU=1        keep the optional `gpu` feature (default features are off)
#   AURORA_HEIF=1       enable HEIF/HEIC support (`heif` feature)
#   AURORA_SIGN=1       sign the RPM; also needs AURORA_KEY and AURORA_CERT
#   AURORA_KEY=...      signing key file (never committed)
#   AURORA_CERT=...     signing certificate file (never committed)
#   AURORA_VALIDATE=1   run `rpm-validator -p regular` on the built RPM
#   AURORA_RPM_CHROOT=  Aurora x86_64 target rootfs (rpm 4.16); builds the
#                       package inside `chroot` so the Aurora signing tools and
#                       validator accept it. Without it a host rpmbuild makes a
#                       package for inspection only.
#   AURORA_PSDK=...     Platform SDK copy with rpmsign-external/rpm-validator
#                       and the GOST engine (default: $HOME/AuroraPlatformSDK/sdks/aurora_psdk)
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

usage() {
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

Output: packaging/aurora/build/<package>-<version>-<release>.<arch>.rpm
EOF
}

[[ $# -le 1 ]] || { usage >&2; exit 2; }

arch="${1:-armv7hl}"
case "$arch" in
    armv7hl)
        rust_target="armv7-unknown-linux-gnueabihf"
        rpm_arch="armv7hl"
        ;;
    aarch64)
        rust_target="aarch64-unknown-linux-gnu"
        rpm_arch="aarch64"
        ;;
    x86_64)
        rust_target="x86_64-unknown-linux-gnu"
        rpm_arch="x86_64"
        ;;
    -h | --help)
        usage
        exit 0
        ;;
    *)
        usage >&2
        die "unknown target '$arch' (expected armv7hl, aarch64 or x86_64)"
        ;;
esac

command -v cross >/dev/null 2>&1 || die "cross is not on PATH (cargo install cross)"
command -v rpmbuild >/dev/null 2>&1 || die "rpmbuild is not on PATH"

full_version="$("$script_dir/version.sh")"
version="${full_version%-*}"
release="${full_version##*-}"
printf '==> PhotoCraft Aurora %s\n' "$full_version"

features=()
if [[ "${AURORA_GPU:-0}" == "1" ]]; then
    features+=(gpu)
fi
if [[ "${AURORA_HEIF:-0}" == "1" ]]; then
    features+=(heif)
fi

cross_args=(build -p photocraft-cli --release --target "$rust_target" --no-default-features)
if [[ ${#features[@]} -gt 0 ]]; then
    joined_features="$(IFS=,; printf '%s' "${features[*]}")"
    cross_args+=(--features "$joined_features")
fi

printf '==> cross %s\n' "${cross_args[*]}"
(cd -- "$repo_root" && PHOTOCRAFT_OVERRIDE_VERSION="$full_version" cross "${cross_args[@]}")

binary="$repo_root/target/$rust_target/release/photocraft-cli"
[[ -f "$binary" ]] || die "cross finished but $binary is missing"

build_dir="$script_dir/build"
stage="$build_dir/stage"
rpm_topdir="$build_dir/rpmbuild"
chroot_root="${AURORA_RPM_CHROOT:-}"
chroot_top=""
chroot_run=()
built=0
cleanup() {
    local status=$?
    if [[ -n "$chroot_top" ]]; then
        "${chroot_run[@]}" rm -rf -- "$chroot_root$chroot_top" || true
    fi
    if [[ $status -eq 0 && $built -eq 1 ]]; then
        rm -rf -- "$stage" "$rpm_topdir"
    fi
}
trap cleanup EXIT
rm -rf -- "$stage" "$rpm_topdir"
mkdir -p -- "$stage" \
    "$rpm_topdir/BUILD" "$rpm_topdir/BUILDROOT" \
    "$rpm_topdir/RPMS" "$rpm_topdir/SOURCES" \
    "$rpm_topdir/SPECS" "$rpm_topdir/SRPMS"
install -Dm755 -- "$binary" "$stage/photocraft-cli"
# The validator's main-binary and desktop checks apply to the CLI package too,
# so stage the desktop entry and rename the icons to the package name.
install -Dm644 -- "$script_dir/rpm/ru.lifeteo.photocraft-cli.desktop" \
    "$stage/ru.lifeteo.photocraft-cli.desktop"
for size in 86x86 108x108 128x128 172x172; do
    install -Dm644 -- "$script_dir/rpm/icons/$size/ru.lifeteo.photocraft.png" \
        "$stage/icons/$size/ru.lifeteo.photocraft-cli.png"
done

spec="$script_dir/rpm/ru.lifeteo.photocraft-cli.spec"

# The packages rpmsign-external and rpm-validator accept are the ones built by
# Aurora's own rpm 4.16. The Aurora x86_64 target in the Platform SDK is a full
# rootfs, so build there with `chroot`; a host rpmbuild only makes a package
# for inspection (its signature header is rejected by the Aurora tools).
if [[ -n "$chroot_root" ]]; then
    [[ -x "$chroot_root/usr/bin/rpmbuild" ]] ||
        die "AURORA_RPM_CHROOT=$chroot_root has no /usr/bin/rpmbuild"
    run=()
    if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
        command -v sudo >/dev/null 2>&1 || die "AURORA_RPM_CHROOT needs root or sudo"
        run=(sudo)
    fi
    chroot_run=("${run[@]}")
    chroot_top="/tmp/photocraft-rpm-$$"
    "${run[@]}" mkdir -p -- "$chroot_root$chroot_top"/{BUILD,RPMS,SOURCES,SPECS,BUILDROOT,STAGE}
    "${run[@]}" cp -a -- "$stage/." "$chroot_root$chroot_top/STAGE/"
    "${run[@]}" cp -- "$spec" "$chroot_root$chroot_top/SPECS/"
    printf '==> rpmbuild (Aurora chroot) %s (%s)\n' "$spec" "$rpm_arch"
    "${run[@]}" env AURORA_STAGE="$chroot_top/STAGE" chroot "$chroot_root" /usr/bin/rpmbuild \
        --target "$rpm_arch" \
        --define 'vendor %{nil}' \
        --define "aurora_version $version" \
        --define "aurora_release $release" \
        --define "_topdir $chroot_top" \
        -bb "$chroot_top/SPECS/$(basename -- "$spec")"
    rpm_dir="$chroot_root$chroot_top/RPMS/$rpm_arch"
else
    rpm_args=(
        --define "_topdir $rpm_topdir"
        --define "_sourcedir $script_dir/rpm"
        --define "aurora_version $version"
        --define "aurora_release $release"
        --target "$rpm_arch"
    )
    # ALT Linux rpm has no armv7hl/aarch64 platform macros: its generated build script
    # aborts on the unknown target and its debuginfo helper cannot find the build
    # root for a foreign arch. The package is prebuilt and has AutoReqProv: no,
    # so these host-only post steps can be skipped there.
    if [[ "$(rpm --eval '%{_vendor}' 2>/dev/null || true)" == "alt" ]]; then
        rpm_args+=(
            --define '___build_pre %{nil}'
            --define '__find_debuginfo_files %{nil}'
        )
    fi
    printf '==> rpmbuild (host preview) %s (%s)\n' "$spec" "$rpm_arch"
    AURORA_STAGE="$stage" rpmbuild -bb "$spec" "${rpm_args[@]}"
    rpm_dir="$rpm_topdir/RPMS/$rpm_arch"
fi

shopt -s nullglob
rpms=("$rpm_dir/ru.lifeteo.photocraft-cli-$version-$release"*.rpm)
shopt -u nullglob
[[ ${#rpms[@]} -eq 1 ]] || die "expected exactly one RPM in $rpm_dir, found ${#rpms[@]}"

artifact="$build_dir/$(basename -- "${rpms[0]}")"
cp -f -- "${rpms[0]}" "$artifact"
built=1

if [[ "${AURORA_SIGN:-0}" == "1" ]]; then
    sdk="${AURORA_PSDK:-$HOME/AuroraPlatformSDK/sdks/aurora_psdk}"
    sign_tool="$(command -v rpmsign-external || true)"
    tool_env=()
    if [[ -x "$sdk/usr/bin/rpmsign-external" ]]; then
        sign_tool="$sdk/usr/bin/rpmsign-external"
        tool_env=(env "LD_LIBRARY_PATH=$sdk/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" "OPENSSL_ENGINES=$sdk/usr/lib/engines-1.1")
    fi
    [[ -n "$sign_tool" ]] || die "rpmsign-external not found (set AURORA_PSDK or PATH)"
    : "${AURORA_KEY:?AURORA_SIGN=1 requires AURORA_KEY}"
    : "${AURORA_CERT:?AURORA_SIGN=1 requires AURORA_CERT}"
    printf '==> sign %s\n' "$artifact"
    "${tool_env[@]}" "$sign_tool" sign --key "$AURORA_KEY" --cert "$AURORA_CERT" "$artifact"
fi

if [[ "${AURORA_VALIDATE:-0}" == "1" ]]; then
    sdk="${AURORA_PSDK:-$HOME/AuroraPlatformSDK/sdks/aurora_psdk}"
    validator_tool="$(command -v rpm-validator || true)"
    tool_env=()
    if [[ -x "$sdk/usr/bin/rpm-validator" ]]; then
        validator_tool="$sdk/usr/bin/rpm-validator"
        tool_env=(env "LD_LIBRARY_PATH=$sdk/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" "OPENSSL_ENGINES=$sdk/usr/lib/engines-1.1")
    fi
    [[ -n "$validator_tool" ]] || die "rpm-validator not found (set AURORA_PSDK or PATH)"
    printf '==> validate %s\n' "$artifact"
    "${tool_env[@]}" "$validator_tool" -p regular "$artifact"
fi

printf '\nRPM:  %s\n' "$artifact"
printf 'note: this run built the CLI; the GUI package is built from apps/photocraft-aurora separately.\n'
