# PhotoCraft GUI for Aurora OS.
#
# The GUI binary (photocraft-aurora) is built separately and staged in
# AURORA_STAGE; packaging/aurora/build.sh builds the headless CLI package.
# The window opens through the Aurora wl_shell backend (docs/aurora-port.md,
# docs/aurora-winit-port.md).
#
# As in the CLI spec, the binary is prebuilt and staged in AURORA_STAGE; only
# the executable is listed under /usr/bin because owning /usr/bin itself is
# rejected by the Aurora package validator.
#
# No /manifest.json by default: Aurora 5.2+ reads it from the package root, but
# 5.1 rejects a root manifest and the install fails. See README.md and the
# commented lines in %%install and %%files.

%global debug_package %{nil}

# Set from packaging/aurora/version.sh: the workspace version (0.23.1) and the
# Aurora release number (packaging/aurora/RELEASE, 2), which is the RPM Release.
# The fallbacks keep `rpmspec -P` happy.
%global aurora_version %{?aurora_version}%{!?aurora_version:0.0.0}
%global aurora_release %{?aurora_release}%{!?aurora_release:1}

# build.sh exports AURORA_STAGE; a plain rpmbuild falls back to _sourcedir.
%global aurora_stage %{getenv:AURORA_STAGE}
%if "%{aurora_stage}" == ""
%global aurora_stage %{_sourcedir}
%endif

Name:           ru.lifeteo.photocraft
Version:        %{aurora_version}
# No %%{?dist}: the build host is not the target OS, so its tag must not leak
# into an Aurora package name.
Release:        %{aurora_release}
Summary:        PhotoCraft image editor for Aurora OS
License:        MIT OR Apache-2.0
URL:            https://github.com/storytold/photocraft
# Legacy tag: Aurora ignores it, but a host rpmbuild on ALT requires it.
Group:          Applications/Graphics
# Prebuilt ELF staged by cross: do not let the build host invent dependencies
# for a foreign userspace (see the CLI spec).
AutoReqProv:    no

%description
PhotoCraft is a native image editor for Aurora OS.
It opens photos and layered documents, runs the engine commands and edits
images with the same code as the desktop application.

%prep
# Nothing to unpack: the GUI binary is staged in AURORA_STAGE.

%build
# Nothing to compile here: the binary is built outside the package.

%install
rm -rf %{buildroot}
install -Dm755 "%{aurora_stage}/photocraft-aurora" "%{buildroot}%{_bindir}/%{name}"
install -Dm644 "%{_sourcedir}/ru.lifeteo.photocraft.desktop" \
    "%{buildroot}%{_datadir}/applications/%{name}.desktop"
for size in 86x86 108x108 128x128 172x172; do
    install -Dm644 "%{_sourcedir}/icons/${size}/%{name}.png" \
        "%{buildroot}%{_datadir}/icons/hicolor/${size}/apps/%{name}.png"
done

# Aurora 5.2+ only. On 5.1 a root manifest is rejected by the validator, so
# this stays off by default; uncomment both lines for a store build:
#install -Dm644 "%{_sourcedir}/manifest.json" "%{buildroot}/manifest.json"

%files
%{_bindir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/86x86/apps/%{name}.png
%{_datadir}/icons/hicolor/108x108/apps/%{name}.png
%{_datadir}/icons/hicolor/128x128/apps/%{name}.png
%{_datadir}/icons/hicolor/172x172/apps/%{name}.png
#/manifest.json
