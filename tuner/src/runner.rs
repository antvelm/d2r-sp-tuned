//! Runs `python build.py ...` in the background and collects its output.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Running(String),
    Done { what: String, code: Option<i32> },
    Failed(String),
}

#[derive(Default)]
struct Shared {
    lines: Vec<String>,
    state: Option<State>,
}

pub struct Runner {
    shared: Arc<Mutex<Shared>>,
    python: Option<Vec<String>>,
    python_override: Option<String>,
}

impl Runner {
    pub fn new(python_override: Option<String>) -> Self {
        Self { shared: Arc::new(Mutex::new(Shared::default())), python: None, python_override }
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

    /// First Python 3.11+ found (build.py needs tomllib).
    fn python(&mut self) -> Result<Vec<String>, String> {
        if let Some(p) = &self.python {
            return Ok(p.clone());
        }
        let mut cands: Vec<Vec<String>> = Vec::new();
        if let Some(p) = &self.python_override {
            cands.push(vec![p.clone()]);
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
            match cmd.output() {
                Ok(o) if o.status.success() => {
                    let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    let minor: u32 = v.strip_prefix("3.").and_then(|m| m.parse().ok()).unwrap_or(0);
                    if minor >= 11 {
                        self.python = Some(c.clone());
                        return Ok(c);
                    }
                    seen.push(format!("{} is Python {v}", c.join(" ")));
                }
                _ => {}
            }
        }
        Err(if seen.is_empty() {
            "Python 3.11+ not found. Install it (SteamOS ships python3) or start the tuner with --python <path>.".into()
        } else {
            format!("Python 3.11+ needed for build.py; found only: {}", seen.join(", "))
        })
    }

    pub fn python_label(&self) -> Option<String> {
        self.python.as_ref().map(|p| p.join(" "))
    }

    /// Runs build.py with `args` from `root`. Returns false if something is already running.
    pub fn start(&mut self, root: &Path, args: &[&str], what: &str, ctx: egui::Context) -> bool {
        if self.busy() {
            return false;
        }
        {
            let mut s = self.shared.lock().unwrap();
            s.lines.clear();
            s.state = Some(State::Running(what.into()));
        }
        let py = match self.python() {
            Ok(p) => p,
            Err(e) => {
                let mut s = self.shared.lock().unwrap();
                s.lines.push(e.clone());
                s.state = Some(State::Failed(e));
                return true;
            }
        };
        let mut cmd = command(&py);
        cmd.arg("-u").arg(root.join("build.py")).args(args);
        cmd.current_dir(root)
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let shared = self.shared.clone();
        let what = what.to_string();
        {
            let mut s = shared.lock().unwrap();
            s.lines.push(format!("$ {} build.py {}", py.join(" "), args.join(" ")));
        }
        std::thread::spawn(move || {
            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let mut s = shared.lock().unwrap();
                    s.lines.push(format!("can't start Python: {e}"));
                    s.state = Some(State::Failed(e.to_string()));
                    ctx.request_repaint();
                    return;
                }
            };
            let out = child.stdout.take().map(|o| pump(o, shared.clone(), ctx.clone()));
            let err = child.stderr.take().map(|e| pump(e, shared.clone(), ctx.clone()));
            let status = child.wait();
            for h in [out, err].into_iter().flatten() {
                let _ = h.join();
            }
            let mut s = shared.lock().unwrap();
            s.state = Some(match status {
                Ok(st) => State::Done { what, code: st.code() },
                Err(e) => State::Failed(e.to_string()),
            });
            ctx.request_repaint();
        });
        true
    }
}

fn pump<R: Read + Send + 'static>(r: R, shared: Arc<Mutex<Shared>>, ctx: egui::Context) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(r).lines() {
            let Ok(line) = line else { break };
            shared.lock().unwrap().lines.push(line);
            ctx.request_repaint();
        }
    })
}

fn command(argv: &[String]) -> Command {
    let mut c = Command::new(&argv[0]);
    c.args(&argv[1..]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up
    }
    c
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
    if cfg!(windows) {
        for base in ["C:/Program Files (x86)", "C:/Program Files", "D:/Program Files (x86)", "D:/Games", "C:/Games", "D:/"] {
            push(PathBuf::from(base).join(SUB));
        }
    } else {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let mut libs = vec![
            home.join(".local/share/Steam/steamapps"),
            home.join(".steam/steam/steamapps"),
        ];
        for media in ["/run/media", "/run/media/deck", "/media"] {
            if let Ok(rd) = std::fs::read_dir(media) {
                for e in rd.flatten() {
                    libs.push(e.path().join("steamapps"));
                    libs.push(e.path().join("SteamLibrary/steamapps"));
                }
            }
        }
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
