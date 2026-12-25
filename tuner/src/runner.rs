//! Runs build jobs (the built-in Rust port of build.py) in the background and collects their output.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Running(String),
    Done { what: String, code: Option<i32> },
}

#[derive(Default)]
struct Shared {
    lines: Vec<String>,
    state: Option<State>,
}

pub struct Runner {
    shared: Arc<Mutex<Shared>>,
}

/// A background job: gets a line logger, returns the exit code (0 = success).
pub type Job = Box<dyn FnOnce(&mut dyn FnMut(&str)) -> i32 + Send>;

impl Runner {
    pub fn new() -> Self {
        Self { shared: Arc::new(Mutex::new(Shared::default())) }
    }

    pub fn state(&self) -> State {
        self.shared.lock().unwrap().state.clone().unwrap_or(State::Idle)
    }

    pub fn busy(&self) -> bool {
        matches!(self.state(), State::Running(_))
    }

    pub fn lines(&self) -> Vec<String> {
        self.shared.lock().unwrap().lines.clone()
    }

    /// Runs `job` on a thread. Returns false if something is already running.
    pub fn start(&mut self, what: &str, ctx: egui::Context, job: Job) -> bool {
        if self.busy() {
            return false;
        }
        {
            let mut s = self.shared.lock().unwrap();
            s.lines.clear();
            s.state = Some(State::Running(what.into()));
        }
        let shared = self.shared.clone();
        let what = what.to_string();
        std::thread::spawn(move || {
            let sh = shared.clone();
            let c2 = ctx.clone();
            let mut log = move |l: &str| {
                sh.lock().unwrap().lines.push(l.to_string());
                c2.request_repaint();
            };
            let code = job(&mut log);
            shared.lock().unwrap().state = Some(State::Done { what, code: Some(code) });
            ctx.request_repaint();
        });
        true
    }
}

/// First Python 3.11+ found. Only `--parity` needs it (to compare against build.py).
pub fn find_python(python_override: Option<&str>) -> Result<Vec<String>, String> {
    let mut cands: Vec<Vec<String>> = Vec::new();
    if let Some(p) = python_override {
        cands.push(vec![p.to_string()]);
    }
    if cfg!(windows) {
        cands.push(vec!["py".into(), "-3".into()]);
        cands.push(vec!["python".into()]);
        cands.push(vec!["python3".into()]);
    } else {
        cands.push(vec!["python3".into()]);
        cands.push(vec!["python".into()]);
    }
    let mut seen = Vec::new();
    for c in cands {
        let mut cmd = command(&c);
        cmd.arg("-c").arg("import sys; print('%d.%d' % sys.version_info[:2])");
        if let Ok(o) = cmd.output() {
            if o.status.success() {
                let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
                let minor: u32 = v.strip_prefix("3.").and_then(|m| m.parse().ok()).unwrap_or(0);
                if minor >= 11 {
                    return Ok(c);
                }
                seen.push(format!("{} is Python {v}", c.join(" ")));
            }
        }
    }
    Err(if seen.is_empty() {
        "Python 3.11+ not found (only --parity needs it). Pass --python <path>.".into()
    } else {
        format!("Python 3.11+ needed for --parity; found only: {}", seen.join(", "))
    })
}

pub fn command(argv: &[String]) -> Command {
    let mut c = Command::new(&argv[0]);
    c.args(&argv[1..]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up
    }
    c
}

/// Opens a folder in the system file manager.
pub fn open_folder(p: &Path) -> Result<(), String> {
    let prog = if cfg!(windows) { "explorer" } else { "xdg-open" };
    Command::new(prog).arg(p).spawn().map(|_| ()).map_err(|e| format!("can't open {}: {e}", p.display()))
}


/// Repo folder: has build.py and settings.toml. Looks next to the exe, its parents, then the cwd.
pub fn find_root(explicit: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(p);
    }
    let ok = |p: &Path| p.join("build.py").is_file() && p.join("settings.toml").is_file();
    let mut starts = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            starts.push(d.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for s in starts {
        let mut d: Option<&Path> = Some(&s);
        while let Some(p) = d {
            if ok(p) {
                return Some(p.to_path_buf());
            }
            d = p.parent();
        }
    }
    None
}

/// D2R installs that look plausible on this machine (Windows defaults, Steam Deck Proton prefixes).
pub fn detect_game_dirs() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let is_d2r = |p: &Path| p.join("D2R.exe").is_file() || p.join(".build.info").is_file();
    let mut push = |p: PathBuf| {
        if is_d2r(&p) && !found.contains(&p) {
            found.push(p);
        }
    };
    const SUB: &str = "Diablo II Resurrected";
    // Plain folders first: home, Documents, Games, Desktop (and one level below Documents/Games).
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
    for base in [home.clone(), home.join("Documents"), home.join("Games"), home.join("Desktop")] {
        push(base.join(SUB));
        if base != home {
            if let Ok(rd) = std::fs::read_dir(&base) {
                for e in rd.flatten() {
                    push(e.path().join(SUB));
                }
            }
        }
    }
    if cfg!(windows) {
        for base in ["C:/Program Files (x86)", "C:/Program Files", "D:/Program Files (x86)", "D:/Games", "C:/Games", "D:/"] {
            push(PathBuf::from(base).join(SUB));
        }
    } else {
        let libs = steam_libs(&home);
        for lib in libs {
            if let Ok(rd) = std::fs::read_dir(lib.join("compatdata")) {
                for e in rd.flatten() {
                    let c = e.path().join("pfx/drive_c");
                    push(c.join("Program Files (x86)").join(SUB));
                    push(c.join("Program Files").join(SUB));
                }
            }
        }
        // Heroic / Lutris style prefixes
        for p in [home.join("Games"), home.join("Games/Heroic/Prefixes")] {
            if let Ok(rd) = std::fs::read_dir(p) {
                for e in rd.flatten() {
                    push(e.path().join("drive_c/Program Files (x86)").join(SUB));
                    push(e.path().join("pfx/drive_c/Program Files (x86)").join(SUB));
                }
            }
        }
    }
    found
}

/// Steam library folders (`steamapps`) on the internal drive and on SD cards.
fn steam_libs(home: &Path) -> Vec<PathBuf> {
    let mut libs = vec![home.join(".local/share/Steam/steamapps"), home.join(".steam/steam/steamapps")];
    for media in ["/run/media", "/run/media/deck", "/media"] {
        if let Ok(rd) = std::fs::read_dir(media) {
            for e in rd.flatten() {
                libs.push(e.path().join("steamapps"));
                libs.push(e.path().join("SteamLibrary/steamapps"));
            }
        }
    }
    libs
}

/// Every "Saved Games/Diablo II Resurrected" folder: the user's own on Windows, one per Proton/Wine prefix on Linux.
pub fn save_dirs() -> Vec<PathBuf> {
    const SAVES: &str = "Saved Games/Diablo II Resurrected";
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
    if cfg!(windows) {
        return vec![home.join(SAVES)];
    }
    let mut prefixes = vec![home.join(".wine")];
    let mut parents: Vec<PathBuf> = steam_libs(&home).into_iter().map(|l| l.join("compatdata")).collect();
    parents.extend([home.join("Games"), home.join("Games/Heroic/Prefixes")]);
    for p in parents {
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() {
                prefixes.push(e.path().join("pfx"));
                prefixes.push(e.path());
            }
        }
    }
    let mut out = Vec::new();
    for p in prefixes {
        if let Ok(users) = std::fs::read_dir(p.join("drive_c/users")) {
            // ~/.steam is a link to ~/.local/share/Steam: resolve, so nothing is listed twice
            for d in users.flatten().filter_map(|u| u.path().join(SAVES).canonicalize().ok()) {
                if !out.contains(&d) {
                    out.push(d);
                }
            }
        }
    }
    out
}
