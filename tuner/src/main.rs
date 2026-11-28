// No console window behind the GUI in release builds on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod input;
mod runner;
mod schema;
mod settings;

use std::path::PathBuf;

const USAGE: &str = "sptuned-tuner [--root <repo folder>] [--python <python>] [--fullscreen | --windowed]

Edits settings.toml of d2r-sp-tuned and runs build.py. Works with a gamepad,
keyboard, mouse or touch. Fullscreen by default on the Steam Deck (gamescope),
windowed elsewhere (F11 toggles).";

fn main() -> eframe::Result {
    let mut root: Option<PathBuf> = None;
    let mut python: Option<String> = None;
    let mut fullscreen: Option<bool> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--root" => root = args.next().map(PathBuf::from),
            "--python" => python = args.next(),
            "--fullscreen" => fullscreen = Some(true),
            "--windowed" => fullscreen = Some(false),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => {
                eprintln!("unknown argument {other}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
    }
    // Steam Deck game mode runs everything under gamescope.
    let on_deck = ["SteamDeck", "GAMESCOPE_WAYLAND_DISPLAY", "SteamGamepadUI"]
        .iter()
        .any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty() && x != "0"));
    let fullscreen = fullscreen.unwrap_or(on_deck);

    let viewport = egui::ViewportBuilder::default()
        .with_title("SPTuned Tuner")
        .with_app_id("sptuned-tuner")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 500.0])
        .with_fullscreen(fullscreen);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "SPTuned Tuner",
        options,
        Box::new(move |cc| Ok(Box::new(app::TunerApp::new(cc, app::Options { root, python, fullscreen })))),
    )
}
