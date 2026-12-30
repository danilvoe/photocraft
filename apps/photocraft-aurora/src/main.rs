//! PhotoCraft on Aurora OS.
//!
//! A thin platform shell around the same `PhotocraftApp` the desktop build opens, so the editor
//! cannot drift between the two. It adds only what the device needs and a desktop host does not:
//!
//! - the shared `/srv/shared` folders, which survive an OS update where `$HOME` may not
//!   ([`aurora_platform::dirs`]);
//! - a GL-only wgpu instance, because Aurora 5.1 ships no Vulkan driver, shared with the canvas;
//! - a check for the system libraries winit and wgpu load at start-up, which some of those
//!   dependencies abort on when they are absent ([`aurora_platform::preflight`]);
//! - `--diagnostics`, because an Aurora device has neither gdb nor a journal to read after a
//!   failed start.
//!
//! Usage: `photocraft [--diagnostics] [--version] [--help]`. `PHOTOCRAFT_OPEN=<file>` opens one
//! document at start-up, because a device's launcher passes no arguments; File › Open uses the
//! in-app file chooser ([`services`]).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod services;

use std::path::{Path, PathBuf};

use aurora_platform::dirs::Identity;
use photocraft_engine::Session;
use photocraft_ui_egui::theme::AppTheme;
use photocraft_ui_egui::window_policy::{self, Backend, Frame, TitleBarPref};
use photocraft_ui_egui::{PhotocraftApp, Prefix, os_window};

/// The window title, and the name eframe reports to the platform.
const APP_NAME: &str = "PhotoCraft";

/// The package identity: `/srv/shared/ru.lifeteo/photocraft` and the package id carry it.
const IDENTITY: Identity = Identity::new("ru.lifeteo", "photocraft");

/// The tablet's screen in points; the window is resizable.
const WINDOW_SIZE: [f32; 2] = [1200.0, 2000.0];

/// The smallest the window may be, so it stays usable on a desktop host, where [`WINDOW_SIZE`] is
/// larger than any monitor.
const MIN_WINDOW_SIZE: [f32; 2] = [760.0, 480.0];

/// The last keyboard inset logged by the window service, so a per-frame read logs only changes.
static LAST_KEYBOARD_INSET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

const USAGE: &str = "\
Usage: photocraft [options]

Options:
  --diagnostics  print the platform, display, library and folder facts, then exit
  --version, -V  print the version, then exit
  --help, -h     print this text, then exit
";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("photocraft: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// What the command line asked for.
#[derive(Default)]
struct Flags {
    help: bool,
    version: bool,
    diagnostics: bool,
}

/// The recognised options, or the message to print for one this build has no meaning for. File
/// arguments are refused rather than ignored: a launch handed a document must not look like it
/// opened it.
fn parse_args(args: impl Iterator<Item = String>) -> Result<Flags, String> {
    let mut flags = Flags::default();
    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => flags.help = true,
            "--version" | "-V" => flags.version = true,
            "--diagnostics" => flags.diagnostics = true,
            other => return Err(format!("unknown argument `{other}`\n{USAGE}")),
        }
    }
    Ok(flags)
}

fn run() -> Result<(), String> {
    let flags = parse_args(std::env::args().skip(1))?;
    if flags.help {
        print!("{USAGE}");
        return Ok(());
    }
    if flags.version {
        println!("{APP_NAME} {} (Aurora)", photocraft_engine::build_info::VERSION);
        return Ok(());
    }
    if flags.diagnostics {
        print_diagnostics();
        return Ok(());
    }
    // Installed before the window: on a device the only record of a failed start is what the
    // process printed, and the logger is off unless `PHOTOCRAFT_LOG` asks for a level.
    aurora_platform::logging::init_from_env("PHOTOCRAFT_LOG");
    // Before the window: a missing library makes winit or wgpu abort, which leaves nothing to read
    // on the device. The check names what to install and exits non-zero instead.
    aurora_platform::preflight::check("PHOTOCRAFT_SKIP_LIB_CHECK")?;
    // Created before the window opens, so the first save or cache write finds them.
    let data_dir = aurora_platform::dirs::data_dir(&IDENTITY);
    let cache_dir = aurora_platform::dirs::cache_dir(&IDENTITY);
    // No logger is installed yet (the desktop app carries its own `logging` module), so these
    // lines reach a console only once the shell has one; `--diagnostics` is what the device can
    // rely on today.
    log::info!(
        "PhotoCraft {} (Aurora) on {}: data folder {}, cache folder {}",
        photocraft_engine::build_info::VERSION,
        std::env::consts::ARCH,
        data_dir.display(),
        cache_dir.display()
    );
    // The suite's own title bar: an Aurora tablet's compositor may draw no frame of its own. The
    // decision is the one `setup_window` installs below.
    let decision = aurora_frame(window_policy::decide_for(Prefix::new("PHOTOCRAFT"), Backend::from_env(), TitleBarPref::Integrated));
    let options = native_options(&decision.frame, data_dir.join("ui.ron"));
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            // `setup_window` is `setup_context` plus the look of the frame the decision chose.
            PhotocraftApp::setup_window(&cc.egui_ctx, AppTheme::default(), decision, Some(&data_dir));
            let mut services = services::native(&cc.egui_ctx, &data_dir);
            // The Maliit keyboard overlays the window instead of resizing it; expose its bottom
            // inset so the app can keep panels and text fields above it.
            if let Some(window) = cc.winit_window().cloned() {
                services.keyboard_inset = Some(Box::new(move || {
                    use std::sync::atomic::Ordering;
                    use winit::platform::wayland::WindowExtWayland as _;
                    let inset = window.ime_keyboard_inset();
                    let bits = inset.to_bits();
                    if LAST_KEYBOARD_INSET.swap(bits, Ordering::Relaxed) != bits {
                        log::info!("Maliit keyboard inset: {inset} pt");
                    }
                    inset
                }));
            }
            let mut app = PhotocraftApp::with_context(cc.egui_ctx.clone(), Session::new(), services);
            app.open_suite(&cc.egui_ctx);
            // The window itself always draws through wgpu; hand the same adapter to the document
            // canvas so it composites on the GPU instead of the CPU path. The device has no
            // command line from the icon, so a launch can still name one document to open:
            // `PHOTOCRAFT_OPEN=/path/to/photo.png`. File › Open uses the in-app chooser (services).
            if let Ok(path) = std::env::var("PHOTOCRAFT_OPEN") {
                open_startup_file(&mut app, Path::new(&path));
            }
            if let Some(rs) = cc.wgpu_render_state.clone() {
                // The window always draws through wgpu; hand the same adapter to the document
                // canvas so it composites on the GPU like the desktop app (the Mali GLES
                // texel-load issue is fixed in the pinned wgpu-hal, docs/aurora-winit-port.md
                // §11.6). `PHOTOCRAFT_CPU_CANVAS=1` keeps the CPU canvas for comparison.
                if std::env::var_os("PHOTOCRAFT_CPU_CANVAS").is_none() {
                    app.set_wgpu(rs);
                    app.start_compositor(&cc.egui_ctx);
                }
            }
            Ok(app)
        }),
    )
    .map_err(|error| format!("the window could not be opened: {error}"))
}

/// The Aurora window keeps the app's own title bar but drops the classic caption buttons: on a
/// tablet the launcher manages the window, so minimize, maximize and close have no place in it.
fn aurora_frame(mut decision: window_policy::Decision) -> window_policy::Decision {
    if let window_policy::Frame::Integrated(captions) = &mut decision.frame {
        captions.layout.left.clear();
        captions.layout.right.clear();
    }
    decision
}

fn native_options(frame: &Frame, persistence_path: PathBuf) -> eframe::NativeOptions {
    let viewport = egui::ViewportBuilder::default()
        .with_app_id(os_window::app_id())
        .with_title(APP_NAME)
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size(MIN_WINDOW_SIZE)
        .with_drag_and_drop(true);
    let mut options = eframe::NativeOptions {
        viewport: window_policy::apply(viewport, frame),
        centered: true,
        // PhotoCraft ships its own fonts (craft-fonts); eframe's system-font provider would make
        // glyph choice machine-dependent, as it would in the desktop app.
        system_font_fallback: false,
        // eframe saves the window geometry and the egui panel sizes beside the settings, as the
        // desktop app does.
        persistence_path: Some(persistence_path),
        ..Default::default()
    };
    // Aurora 5.1 has no Vulkan driver, so a wgpu instance left on the default backends finds no
    // adapter at all there. `PHOTOCRAFT_GL=1` asks for the same instance on a desktop host, which
    // is where the device's renderer can be exercised with a debugger.
    if (aurora_platform::is_aurora() || gl_requested())
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup
    {
        create.instance_descriptor.backends = eframe::wgpu::Backends::GL;
    }
    options
}

/// Open the one document `PHOTOCRAFT_OPEN` names, reporting why when it cannot.
fn open_startup_file(app: &mut PhotocraftApp, path: &Path) {
    match std::fs::read(path) {
        Ok(bytes) => {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("document");
            if let Err(error) = app.open_bytes(name, &bytes) {
                log::warn!("PHOTOCRAFT_OPEN: `{}` could not be opened: {error}", path.display());
            }
        }
        Err(error) => log::warn!("PHOTOCRAFT_OPEN: `{}` could not be read: {error}", path.display()),
    }
}

/// Whether the launch asks for the GL-only wgpu instance on a host that also has Vulkan.
fn gl_requested() -> bool {
    std::env::var("PHOTOCRAFT_GL").is_ok_and(|value| !value.is_empty() && value != "0")
}

/// The facts worth having from a device with no debugger, printed before anything else starts.
fn print_diagnostics() {
    let aurora = aurora_platform::is_aurora();
    let dirs = aurora_platform::dirs::current(&IDENTITY);
    let missing = aurora_platform::preflight::missing_here();
    println!("{APP_NAME} {} (Aurora shell)", photocraft_engine::build_info::VERSION);
    println!("os: {} ({})", std::env::consts::OS, aurora_platform::os_release_name().as_deref().unwrap_or("no /etc/os-release"));
    println!("arch: {} ({} bit)", std::env::consts::ARCH, usize::BITS);
    println!("WAYLAND_DISPLAY: {}", presence("WAYLAND_DISPLAY"));
    println!("DISPLAY: {}", presence("DISPLAY"));
    println!("Aurora OS: {}", yes_no(aurora));
    println!("required libraries: {}", aurora_platform::preflight::REQUIRED.join(", "));
    println!("library check: {}", if missing.is_empty() { "ok".to_owned() } else { format!("missing {}", missing.join(", ")) });
    println!("data folder: {} ({})", dirs.data.display(), existing(&dirs.data));
    println!("cache folder: {} ({})", dirs.cache.display(), existing(&dirs.cache));
}

/// Whether `name` is in the environment, without printing its value: a display name can name a
/// socket that belongs to another session.
fn presence(name: &str) -> &'static str {
    match std::env::var_os(name) {
        Some(value) if !value.is_empty() => "set",
        Some(_) => "empty",
        None => "unset",
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn existing(path: &Path) -> &'static str {
    if path.is_dir() { "exists" } else { "not there yet" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> std::vec::IntoIter<String> {
        values.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn long_and_short_forms_ask_for_the_same_thing() {
        assert!(parse_args(args(&["--version"])).is_ok_and(|flags| flags.version && !flags.help && !flags.diagnostics));
        assert!(parse_args(args(&["-V"])).is_ok_and(|flags| flags.version));
        assert!(parse_args(args(&["-h"])).is_ok_and(|flags| flags.help));
        assert!(parse_args(args(&["--diagnostics"])).is_ok_and(|flags| flags.diagnostics));
    }

    #[test]
    fn unknown_arguments_are_refused() {
        // A document this build can't open must not look opened.
        assert!(parse_args(args(&["photo.png"])).is_err());
        assert!(parse_args(args(&["--safe-gpu"])).is_err());
    }

    #[test]
    fn the_aurora_frame_has_no_caption_buttons() {
        use craft::window::policy::{CaptionFamily, Captions, Decision, Desktop, DesktopKind};
        let frame = window_policy::Frame::Integrated(Captions {
            family: CaptionFamily::Generic,
            layout: craft::window::Layout { left: vec![craft::window::Button::Maximize], right: vec![craft::window::Button::Close] },
        });
        let decision = Decision { frame, overridden: None, desktop: Desktop { kind: DesktopKind::Other, ssd: Some(false), gtk_theme: None, icon_theme: None } };
        let frame = aurora_frame(decision).frame;
        let empty = matches!(&frame, window_policy::Frame::Integrated(captions) if captions.layout.left.is_empty() && captions.layout.right.is_empty());
        assert!(empty, "expected an integrated frame without caption buttons, got {frame:?}");
    }
}
