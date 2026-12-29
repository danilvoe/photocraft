# PhotoCraft headless CLI for Aurora OS.
#
# This is a binary-only package: packaging/aurora/build.sh cross-compiles the
# CLI with `cross` and puts the executable in the directory named by
# AURORA_STAGE. There is nothing to unpack or compile here.
#
# Only the binary is listed under /usr/bin: owning /usr/bin itself is rejected
# by the Aurora package validator.
#
# There is deliberately no /manifest.json here. Aurora 5.2+ reads a root
# manifest with minOSVersion, but 5.1 rejects a root manifest and the install
# fails, so a manifest is opt-in for a 5.2+ store build (see README.md and the
# commented lines in %%install and %%files).

%global debug_package %{nil}

# Set by build.sh from packaging/aurora/version.sh: the workspace version
# (0.23.1) and the Aurora release number (packaging/aurora/RELEASE, 2), which
# is the RPM Release. The fallbacks only keep the file parseable for `rpmspec -P`
# on its own.
%global aurora_version %{?aurora_version}%{!?aurora_version:0.0.0}
%global aurora_release %{?aurora_release}%{!?aurora_release:1}

# build.sh exports AURORA_STAGE; a plain rpmbuild falls back to _sourcedir.
%global aurora_stage %{getenv:AURORA_STAGE}
%if "%{aurora_stage}" == ""
%global aurora_stage %{_sourcedir}
%endif

Name:           ru.lifeteo.photocraft-cli
Version:        %{aurora_version}
# No %%{?dist}: the build host is not the target OS, so its tag must not leak
# into an Aurora package name.
Release:        %{aurora_release}
Summary:        Headless PhotoCraft for Aurora OS
License:        MIT OR Apache-2.0
URL:            https://github.com/storytold/photocraft
# Legacy tag: Aurora ignores it, but a host rpmbuild on ALT requires it.
Group:          Applications/Graphics
# The ELF is prebuilt by cross outside the Aurora build root, so host-generated
# dependencies (rtld(GNU_HASH) on Fedora, nothing on ALT) are not portable to
# Aurora. Aurora 5.1 ships the libc/libgcc the binary needs.
AutoReqProv:    no

%description
PhotoCraft is a native image editor for Aurora OS.
This package contains the headless command line interface, which converts,
inspects and batches images and runs the automation (MCP) server.

%prep
# Nothing to unpack: build.sh stages the cross-compiled binary.

%build
# Nothing to compile: the binary is prebuilt by build.sh.

%install
rm -rf %{buildroot}
# The validator treats the file named after the package as the main binary and
# rejects any other executable under /usr/bin (including symlinks), so this
# package installs one binary, named after the package.
install -Dm755 "%{aurora_stage}/photocraft-cli" "%{buildroot}%{_bindir}/%{name}"
install -Dm644 "%{aurora_stage}/%{name}.desktop" "%{buildroot}%{_datadir}/applications/%{name}.desktop"
for size in 86x86 108x108 128x128 172x172; do
    install -Dm644 "%{aurora_stage}/icons/${size}/%{name}.png" "%{buildroot}%{_datadir}/icons/hicolor/${size}/apps/%{name}.png"
done

# Aurora 5.2+ only. On 5.1 a root manifest is rejected by the validator, so
# this stays off by default; uncomment both lines for a store build:
#install -Dm644 "%{_sourcedir}/manifest.json" "%{buildroot}/manifest.json"

%files
%{_bindir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/*/apps/%{name}.png
#/manifest.json
