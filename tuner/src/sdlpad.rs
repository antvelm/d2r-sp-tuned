//! Gamepads through SDL2's GameController API, loaded at runtime (no build dependency).
//!
//! Steam Input is built around SDL: for a game it launches, Steam exposes a virtual
//! Xbox-style pad and tells SDL (via environment hints) to ignore the raw devices.
//! SteamOS ships libSDL2, so on the Deck this is the most reliable way to read the
//! controller. If SDL2 isn't there, input.rs falls back to gilrs.

use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr};

type Gc = *mut c_void;

#[derive(Default, Clone, Copy, Debug)]
pub struct PadState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub lb: bool,
    pub rb: bool,
    pub lt: f32,
    pub rt: f32,
    pub start: bool,
    pub back: bool,
    pub lx: f32,
    /// Up is positive (like gilrs).
    pub ly: f32,
}

impl PadState {
    pub fn pressed_name(&self) -> Option<&'static str> {
        let list = [
            (self.a, "A"),
            (self.b, "B"),
            (self.x, "X"),
            (self.y, "Y"),
            (self.lb, "LB"),
            (self.rb, "RB"),
            (self.lt > 0.5, "LT"),
            (self.rt > 0.5, "RT"),
            (self.start, "Start"),
            (self.back, "Back/View"),
            (self.up, "D-pad up"),
            (self.down, "D-pad down"),
            (self.left, "D-pad left"),
            (self.right, "D-pad right"),
        ];
        list.iter().find(|(on, _)| *on).map(|(_, n)| *n)
    }
}

struct Fns {
    init: unsafe extern "C" fn(u32) -> c_int,
    set_hint: unsafe extern "C" fn(*const c_char, *const c_char) -> c_int,
    set_hint_prio: unsafe extern "C" fn(*const c_char, *const c_char, c_int) -> c_int,
    get_error: unsafe extern "C" fn() -> *const c_char,
    num_joysticks: unsafe extern "C" fn() -> c_int,
    is_game_controller: unsafe extern "C" fn(c_int) -> c_int,
    device_instance_id: unsafe extern "C" fn(c_int) -> i32,
    gc_open: unsafe extern "C" fn(c_int) -> Gc,
    gc_close: unsafe extern "C" fn(Gc),
    gc_update: unsafe extern "C" fn(),
    gc_attached: unsafe extern "C" fn(Gc) -> c_int,
    gc_name: unsafe extern "C" fn(Gc) -> *const c_char,
    gc_button: unsafe extern "C" fn(Gc, c_int) -> u8,
    gc_axis: unsafe extern "C" fn(Gc, c_int) -> i16,
    gc_event_state: unsafe extern "C" fn(c_int) -> c_int,
    js_event_state: unsafe extern "C" fn(c_int) -> c_int,
}

pub struct Sdl {
    _lib: Library,
    f: Fns,
    open: Vec<(i32, Gc, String)>,
}

const SDL_INIT_GAMECONTROLLER: u32 = 0x0000_2000;

impl Sdl {
    /// Loads SDL2 and starts its controller subsystem. Err explains why not.
    pub fn new() -> Result<Self, String> {
        let names: &[&str] = if cfg!(windows) {
            &["SDL2.dll"]
        } else if cfg!(target_os = "macos") {
            &["libSDL2-2.0.0.dylib", "libSDL2.dylib"]
        } else {
            &["libSDL2-2.0.so.0", "libSDL2-2.0.so", "libSDL2.so"]
        };
        let mut last = String::new();
        let lib = names
            .iter()
            .find_map(|n| match unsafe { Library::new(n) } {
                Ok(l) => Some(l),
                Err(e) => {
                    last = e.to_string();
                    None
                }
            })
            .ok_or_else(|| format!("SDL2 not found ({last})"))?;
        macro_rules! sym {
            ($name:literal) => {
                *unsafe { lib.get(concat!($name, "\0").as_bytes()) }.map_err(|e| format!("SDL2: {} missing: {e}", $name))?
            };
        }
        let f = Fns {
            init: sym!("SDL_Init"),
            set_hint: sym!("SDL_SetHint"),
            set_hint_prio: sym!("SDL_SetHintWithPriority"),
            get_error: sym!("SDL_GetError"),
            num_joysticks: sym!("SDL_NumJoysticks"),
            is_game_controller: sym!("SDL_IsGameController"),
            device_instance_id: sym!("SDL_JoystickGetDeviceInstanceID"),
            gc_open: sym!("SDL_GameControllerOpen"),
            gc_close: sym!("SDL_GameControllerClose"),
            gc_update: sym!("SDL_GameControllerUpdate"),
            gc_attached: sym!("SDL_GameControllerGetAttached"),
            gc_name: sym!("SDL_GameControllerName"),
            gc_button: sym!("SDL_GameControllerGetButton"),
            gc_axis: sym!("SDL_GameControllerGetAxis"),
            gc_event_state: sym!("SDL_GameControllerEventState"),
            js_event_state: sym!("SDL_JoystickEventState"),
        };
        unsafe {
            // We don't own the window or the process signals; only read controllers.
            for (k, v) in [
                (c"SDL_NO_SIGNAL_HANDLERS", c"1"),
                (c"SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", c"1"),
            ] {
                (f.set_hint)(k.as_ptr(), v.as_ptr());
            }
            // Steam sets these for apps it launches, to hide the Deck's raw controller
            // behind its virtual pad. With a keyboard layout there is no virtual pad, so
            // the app would see no controller at all: read the raw one too. Inputs from
            // both are merged per action, so nothing fires twice.
            const SDL_HINT_OVERRIDE: c_int = 2;
            for (k, v) in [
                (c"SDL_GAMECONTROLLER_IGNORE_DEVICES", c""),
                (c"SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT", c""),
                (c"SDL_JOYSTICK_HIDAPI_STEAMDECK", c"1"),
            ] {
                (f.set_hint_prio)(k.as_ptr(), v.as_ptr(), SDL_HINT_OVERRIDE);
            }
            if (f.init)(SDL_INIT_GAMECONTROLLER) != 0 {
                return Err(format!("SDL_Init failed: {}", cstr((f.get_error)())));
            }
            // Poll state directly; don't fill SDL's event queue we never read.
            (f.gc_event_state)(0);
            (f.js_event_state)(0);
        }
        Ok(Self { _lib: lib, f, open: Vec::new() })
    }

    /// Updates controller state, opens new controllers, drops unplugged ones.
    pub fn poll(&mut self) -> Vec<(String, PadState)> {
        let f = &self.f;
        unsafe {
            (f.gc_update)();
            self.open.retain(|(_, gc, _)| {
                let ok = (f.gc_attached)(*gc) != 0;
                if !ok {
                    (f.gc_close)(*gc);
                }
                ok
            });
            for i in 0..(f.num_joysticks)().max(0) {
                if (f.is_game_controller)(i) == 0 {
                    continue;
                }
                let id = (f.device_instance_id)(i);
                if self.open.iter().any(|o| o.0 == id) {
                    continue;
                }
                let gc = (f.gc_open)(i);
                if !gc.is_null() {
                    self.open.push((id, gc, cstr((f.gc_name)(gc))));
                }
            }
            self.open
                .iter()
                .map(|(_, gc, name)| {
                    let b = |n: c_int| (f.gc_button)(*gc, n) != 0;
                    let ax = |n: c_int| (f.gc_axis)(*gc, n) as f32 / 32767.0;
                    let st = PadState {
                        a: b(0),
                        b: b(1),
                        x: b(2),
                        y: b(3),
                        back: b(4),
                        start: b(6),
                        lb: b(9),
                        rb: b(10),
                        up: b(11),
                        down: b(12),
                        left: b(13),
                        right: b(14),
                        lx: ax(0),
                        ly: -ax(1),
                        lt: ax(4),
                        rt: ax(5),
                    };
                    (name.clone(), st)
                })
                .collect()
        }
    }
}

fn cstr(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
