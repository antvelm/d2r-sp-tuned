//! Gamepad (gilrs) + keyboard merged into one set of navigation actions, with key repeat.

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
    gilrs: Option<Gilrs>,
    held_since: HashMap<Act, (Instant, Instant, u32)>,
    /// Last gamepad button seen (Setup tab shows it, handy to check Steam Input mappings).
    pub last_button: Option<String>,
    pub pad_name: Option<String>,
    pub last_was_pad: bool,
}

impl Input {
    pub fn new() -> Self {
        let gilrs = Gilrs::new().ok();
        Self { gilrs, held_since: HashMap::new(), pad_name: None, last_was_pad: false, last_button: None }
    }

    /// Actions fired this frame. `text_editing`: a text box has keyboard focus,
    /// so only Enter/Escape (and the pad's A/B) are taken from it.
    pub fn poll(&mut self, ctx: &egui::Context, text_editing: bool) -> Vec<Act> {
        let mut held: Vec<Act> = Vec::new();
        let mut pad_any = false;

        if let Some(g) = self.gilrs.as_mut() {
            while let Some(ev) = g.next_event() {
                if let gilrs::EventType::ButtonPressed(b, _) = ev.event {
                    self.last_button = Some(format!("{b:?}"));
                }
            }
            self.pad_name = None;
            for (_, pad) in g.gamepads() {
                if !pad.is_connected() {
                    continue;
                }
                self.pad_name.get_or_insert_with(|| pad.name().to_string());
                let x = pad.value(Axis::LeftStickX);
                let y = pad.value(Axis::LeftStickY);
                let map = [
                    (Act::Up, pad.is_pressed(Button::DPadUp) || y > STICK),
                    (Act::Down, pad.is_pressed(Button::DPadDown) || y < -STICK),
                    (Act::Left, pad.is_pressed(Button::DPadLeft) || x < -STICK),
                    (Act::Right, pad.is_pressed(Button::DPadRight) || x > STICK),
                    (Act::Accept, pad.is_pressed(Button::South)),
                    (Act::Back, pad.is_pressed(Button::East)),
                    (Act::Delete, pad.is_pressed(Button::West)),
                    (Act::Reset, pad.is_pressed(Button::North)),
                    // Tabs: LT/RT (analog on the Deck, so also read the axes) or LB/RB.
                    (
                        Act::PrevTab,
                        pad.is_pressed(Button::LeftTrigger2)
                            || pad.value(Axis::LeftZ) > TRIGGER
                            || pad.is_pressed(Button::LeftTrigger),
                    ),
                    (
                        Act::NextTab,
                        pad.is_pressed(Button::RightTrigger2)
                            || pad.value(Axis::RightZ) > TRIGGER
                            || pad.is_pressed(Button::RightTrigger),
                    ),
                    (Act::Build, pad.is_pressed(Button::Start)),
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
        } else if key_any {
            self.last_was_pad = false;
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
        self.gilrs.is_some()
    }
}
