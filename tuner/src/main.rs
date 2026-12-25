// No console window behind the GUI in release builds on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod build;
mod craft;
mod input;
mod runner;
mod sdlpad;
mod schema;
mod settings;
mod upgrade;

use std::path::PathBuf;

const USAGE: &str = "sptuned-tuner [--root <repo folder>] [--fullscreen | --windowed]
sptuned-tuner --build | --dry-run | --check   [--root <repo folder>] [--settings <file>]
sptuned-tuner --parity [--python <python>]   [--root <repo folder>]
sptuned-tuner --pad-test [seconds]

Edits settings.toml of d2r-sp-tuned and builds the mod (no Python needed).
Works with a gamepad, keyboard, mouse or touch. Fullscreen by default on the
Steam Deck (gamescope), windowed elsewhere (F11 toggles).

  --build     build the mod from settings.toml without opening the window
  --dry-run   show what the build would change, write nothing
  --check     is the built mod current for the installed game? (exit 1 if not)
  --parity    build with this app and with `python build.py` for several
              settings variants and compare every output file (dev check)
  --pad-test  list controllers the app can see and print button presses";

#[derive(PartialEq)]
enum Mode {
    Gui,
    Build,
    DryRun,
    Check,
    Parity,
}

fn main() {
    let mut root: Option<PathBuf> = None;
    let mut settings: Option<PathBuf> = None;
    let mut python: Option<String> = None;
    let mut fullscreen: Option<bool> = None;
    let mut mode = Mode::Gui;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--root" => root = args.next().map(PathBuf::from),
            "--settings" => settings = args.next().map(PathBuf::from),
            "--python" => python = args.next(),
            "--fullscreen" => fullscreen = Some(true),
            "--windowed" => fullscreen = Some(false),
            "--build" => mode = Mode::Build,
            "--dry-run" => mode = Mode::DryRun,
            "--check" => mode = Mode::Check,
            "--parity" => mode = Mode::Parity,
            "--pad-test" => {
                attach_console();
                let secs = args.next().and_then(|s| s.parse().ok()).unwrap_or(15);
                input::Input::new(false).pad_test(secs);
                return;
            }
            "-h" | "--help" => {
                attach_console();
                println!("{USAGE}");
                return;
            }
            other => {
                attach_console();
                eprintln!("unknown argument {other}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
    }
    if mode != Mode::Gui {
        attach_console();
        std::process::exit(headless(mode, root, settings, python));
    }

    // Steam Deck game mode runs everything under gamescope.
    let gamescope = ["SteamDeck", "GAMESCOPE_WAYLAND_DISPLAY", "SteamGamepadUI"]
        .iter()
        .any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty() && x != "0"));
    let fullscreen = fullscreen.unwrap_or(gamescope);
    let deck = gamescope || is_steam_deck();
    let viewport = egui::ViewportBuilder::default()
        .with_title("SPTuned Tuner")
        .with_app_id("sptuned-tuner")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 500.0])
        .with_fullscreen(fullscreen);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let res = eframe::run_native(
        "SPTuned Tuner",
        options,
        Box::new(move |cc| Ok(Box::new(app::TunerApp::new(cc, app::Options { root, fullscreen, deck })))),
    );
    if let Err(e) = res {
        attach_console();
        eprintln!("can't open the window: {e}");
        std::process::exit(1);
    }
}

fn headless(mode: Mode, root: Option<PathBuf>, settings: Option<PathBuf>, python: Option<String>) -> i32 {
    let Some(root) = runner::find_root(root) else {
        eprintln!("can't find the d2r-sp-tuned folder (build.py + settings.toml); pass --root <folder>");
        return 2;
    };
    let settings = settings.unwrap_or_else(|| root.join("settings.toml"));
    let mut out = |l: &str| println!("{l}");
    let res = match mode {
        Mode::Build | Mode::DryRun => {
            let opts = build::Opts { dry_run: mode == Mode::DryRun, no_check: false };
            build::run(&root, &settings, opts, &mut out).map(|_| 0)
        }
        Mode::Check => build::check(&root, &settings).map(|(ok, lines)| {
            for l in lines {
                println!("{l}");
            }
            if ok { 0 } else { 1 }
        }),
        Mode::Parity => runner::find_python(python.as_deref())
            .and_then(|py| build::parity::run(&root, &py, &mut out))
            .map(|ok| if ok { 0 } else { 1 }),
        Mode::Gui => Ok(0),
    };
    res.unwrap_or_else(|e| {
        eprintln!("ERROR: {e}");
        1
    })
}

/// Release builds on Windows are GUI programs: borrow the parent console for CLI output.
#[cfg(windows)]
fn attach_console() {
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
        fn GetStdHandle(n: u32) -> isize;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if h == 0 || h == -1 {
            AttachConsole(u32::MAX); // ATTACH_PARENT_PROCESS
        }
    }
}

#[cfg(not(windows))]
fn attach_console() {}

/// Steam Deck hardware (also true in Desktop Mode).
fn is_steam_deck() -> bool {
    std::fs::read_to_string("/sys/devices/virtual/dmi/id/board_vendor").is_ok_and(|v| v.trim() == "Valve")
}
