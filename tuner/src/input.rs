//! Gamepads (SDL2 first, gilrs as fallback) + keyboard merged into one set of
//! navigation actions, with key repeat.

use crate::sdlpad::{PadState, Sdl};
use egui::Key;
use gilrs::{Axis, Button, Gilrs};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Up,
    Down,
    Left,
    Right,
    BigLeft,
    BigRight,
    Accept,
    Back,
    Reset,
    Delete,
    PrevTab,
    NextTab,
    Build,
    Fullscreen,
}

const REPEATS: &[Act] = &[Act::Up, Act::Down, Act::Left, Act::Right, Act::BigLeft, Act::BigRight];
const FIRST_DELAY: Duration = Duration::from_millis(380);
const REPEAT_EVERY: Duration = Duration::from_millis(70);
const STICK: f32 = 0.55;
const TRIGGER: f32 = 0.5;
/// Holding left/right this many repeats switches to big steps.
const ACCEL_AFTER: u32 = 6;

pub struct Input {
    sdl: Option<Sdl>,
    gilrs: Option<Gilrs>,
    /// One line per backend, for the Setup tab and --pad-test.
    pub backends: Vec<String>,
    held_since: HashMap<Act, (Instant, Instant, u32)>,
    /// Last gamepad button seen (Setup tab shows it, handy to check Steam Input mappings).
    pub last_button: Option<String>,
    pub pad_name: Option<String>,
    pub last_was_pad: bool,
    /// Any key or gamepad input yet (used to tell "Steam sends keyboard" apart from "no input").
    pub keys_seen: bool,
    /// Running on the Steam Deck: always show gamepad hints (Steam may send keys for buttons).
    pub deck: bool,
}

/// Both backends, as one list of (name, state).
fn gilrs_pads(g: &mut Gilrs) -> Vec<(String, PadState)> {
    while g.next_event().is_some() {}
    g.gamepads()
        .filter(|(_, p)| p.is_connected())
        .map(|(_, p)| {
            let st = PadState {
                up: p.is_pressed(Button::DPadUp),
                down: p.is_pressed(Button::DPadDown),
                left: p.is_pressed(Button::DPadLeft),
                right: p.is_pressed(Button::DPadRight),
                a: p.is_pressed(Button::South),
                b: p.is_pressed(Button::East),
                x: p.is_pressed(Button::West),
                y: p.is_pressed(Button::North),
                lb: p.is_pressed(Button::LeftTrigger),
                rb: p.is_pressed(Button::RightTrigger),
                lt: if p.is_pressed(Button::LeftTrigger2) { 1.0 } else { p.value(Axis::LeftZ).max(0.0) },
                rt: if p.is_pressed(Button::RightTrigger2) { 1.0 } else { p.value(Axis::RightZ).max(0.0) },
                start: p.is_pressed(Button::Start),
                back: p.is_pressed(Button::Select),
                lx: p.value(Axis::LeftStickX),
                ly: p.value(Axis::LeftStickY),
            };
            (p.name().to_string(), st)
        })
        .collect()
}

impl Input {
    pub fn new(prefer_pad_hints: bool) -> Self {
        let mut backends = Vec::new();
        let sdl = match Sdl::new() {
            Ok(s) => {
                backends.push("SDL2: ready".to_string());
                Some(s)
            }
            Err(e) => {
                backends.push(format!("SDL2: {e}"));
                None
            }
        };
        let gilrs = match Gilrs::new() {
            Ok(g) => {
                backends.push("gilrs: ready".to_string());
                Some(g)
            }
            Err(e) => {
                backends.push(format!("gilrs: {e}"));
                None
            }
        };
        Self {
            sdl,
            gilrs,
            backends,
            held_since: HashMap::new(),
            pad_name: None,
            last_was_pad: prefer_pad_hints,
            deck: prefer_pad_hints,
            last_button: None,
            keys_seen: false,
        }
    }

    /// Every connected controller from every backend.
    pub fn pads(&mut self) -> Vec<(String, PadState)> {
        let mut out = Vec::new();
        if let Some(s) = self.sdl.as_mut() {
            out.extend(s.poll().into_iter().map(|(n, p)| (format!("{n} (SDL)"), p)));
        }
        if let Some(g) = self.gilrs.as_mut() {
            out.extend(gilrs_pads(g).into_iter().map(|(n, p)| (format!("{n} (gilrs)"), p)));
        }
        out
    }

    /// Actions fired this frame. `text_editing`: a text box has keyboard focus,
    /// so only Enter/Escape (and the pad's A/B) are taken from it.
    pub fn poll(&mut self, ctx: &egui::Context, text_editing: bool) -> Vec<Act> {
        let mut held: Vec<Act> = Vec::new();
        let mut pad_any = false;

        let pads = self.pads();
        self.pad_name = pads.first().map(|p| p.0.clone());
        for (_, p) in &pads {
            if let Some(n) = p.pressed_name() {
                self.last_button = Some(n.to_string());
            }
            let map = [
                (Act::Up, p.up || p.ly > STICK),
                (Act::Down, p.down || p.ly < -STICK),
                (Act::Left, p.left || p.lx < -STICK),
                (Act::Right, p.right || p.lx > STICK),
                (Act::Accept, p.a),
                (Act::Back, p.b),
                (Act::Delete, p.x),
                (Act::Reset, p.y),
                // Tabs: LT/RT (analog) or LB/RB.
                (Act::PrevTab, p.lt > TRIGGER || p.lb),
                (Act::NextTab, p.rt > TRIGGER || p.rb),
                (Act::Build, p.start),
            ];
            for (a, on) in map {
                if on {
                    pad_any = true;
                    if !(text_editing && !matches!(a, Act::Accept | Act::Back)) {
                        held.push(a);
                    }
                }
            }
        }

        let mut key_any = false;
        ctx.input(|i| {
            let shift = i.modifiers.shift;
            let mut k = |a: Act, keys: &[Key]| {
                if keys.iter().any(|k| i.key_down(*k) || i.key_pressed(*k)) {
                    key_any = true;
                    held.push(a);
                }
            };
            if text_editing {
                k(Act::Accept, &[Key::Enter]);
                k(Act::Back, &[Key::Escape]);
                return;
            }
            k(Act::Up, &[Key::ArrowUp, Key::W]);
            k(Act::Down, &[Key::ArrowDown, Key::S]);
            if shift {
                k(Act::BigLeft, &[Key::ArrowLeft, Key::A]);
                k(Act::BigRight, &[Key::ArrowRight, Key::D]);
            } else {
                k(Act::Left, &[Key::ArrowLeft, Key::A]);
                k(Act::Right, &[Key::ArrowRight, Key::D]);
            }
            k(Act::Accept, &[Key::Enter, Key::Space]);
            k(Act::Back, &[Key::Escape, Key::Backspace]);
            k(Act::Reset, &[Key::R]);
            k(Act::Delete, &[Key::Delete, Key::X]);
            k(Act::PrevTab, &[Key::Q, Key::PageUp]);
            k(Act::NextTab, &[Key::E, Key::PageDown, Key::Tab]);
            k(Act::Build, &[Key::F5]);
            k(Act::Fullscreen, &[Key::F11]);
        });
        if pad_any {
            self.last_was_pad = true;
            self.keys_seen = true;
        } else if key_any {
            self.keys_seen = true;
            if !self.deck {
                self.last_was_pad = false;
            }
        }

        let now = Instant::now();
        let mut fired = Vec::new();
        self.held_since.retain(|a, _| held.contains(a));
        for a in held {
            match self.held_since.get_mut(&a) {
                None => {
                    self.held_since.insert(a, (now, now, 0));
                    if !fired.contains(&a) {
                        fired.push(a);
                    }
                }
                Some((start, last, n)) => {
                    if REPEATS.contains(&a)
                        && now.duration_since(*start) >= FIRST_DELAY
                        && now.duration_since(*last) >= REPEAT_EVERY
                        && !fired.contains(&a)
                    {
                        *last = now;
                        *n += 1;
                        // held left/right speeds up into big steps
                        let a = match a {
                            Act::Left if *n > ACCEL_AFTER => Act::BigLeft,
                            Act::Right if *n > ACCEL_AFTER => Act::BigRight,
                            a => a,
                        };
                        fired.push(a);
                    }
                }
            }
        }
        fired
    }

    pub fn has_gamepad_support(&self) -> bool {
        self.gilrs.is_some() || self.sdl.is_some()
    }

    /// `--pad-test`: prints backends, connected controllers and button presses for `secs` seconds.
    pub fn pad_test(&mut self, secs: u64) {
        for b in &self.backends {
            println!("{b}");
        }
        for v in ["SteamDeck", "SteamGameId", "SteamAppId", "GAMESCOPE_WAYLAND_DISPLAY", "SDL_GAMECONTROLLER_IGNORE_DEVICES", "SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD"] {
            if let Some(x) = std::env::var_os(v) {
                println!("env {v}={}", x.to_string_lossy());
            }
        }
        println!("press buttons for {secs} s ...");
        let end = Instant::now() + Duration::from_secs(secs);
        let mut names: Vec<String> = vec!["?".into()];
        let mut last: Option<String> = None;
        while Instant::now() < end {
            let pads = self.pads();
            let now: Vec<String> = pads.iter().map(|p| p.0.clone()).collect();
            if now != names {
                println!("controllers: {}", if now.is_empty() { "none".to_string() } else { now.join(", ") });
                names = now;
            }
            let pressed = pads.iter().find_map(|(n, p)| p.pressed_name().map(|b| format!("{b} on {n}")));
            if pressed.is_some() && pressed != last {
                println!("pressed: {}", pressed.as_ref().unwrap());
            }
            last = pressed;
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}
