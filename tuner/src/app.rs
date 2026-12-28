//! The tuner UI: tabs of rows, one focused row, driven by gamepad, keyboard, mouse or touch.

mod craft_tab;

use crate::input::{Act, Input};
use crate::runner::{self, Runner, State};
use crate::schema::{self, Field, Kind, PVal};
use crate::settings::{self, Settings};
use crate::upgrade::{self, Plan, Stock, Stone};
use egui::{Align2, Color32, FontId, RichText, Sense, Stroke, Vec2};
use craft_tab::{CRow, CraftUi};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const ROW_H: f32 = 50.0;
const VALUE_W: f32 = 300.0;

const ACCENT: Color32 = Color32::from_rgb(201, 152, 64); // Diablo gold
const ACCENT_BG: Color32 = Color32::from_rgb(58, 44, 22);
const DIM: Color32 = Color32::from_rgb(130, 130, 130);
const TEXT: Color32 = Color32::from_rgb(225, 222, 214);
const GOOD: Color32 = Color32::from_rgb(110, 190, 110);
const BAD: Color32 = Color32::from_rgb(225, 95, 85);
const WARN: Color32 = Color32::from_rgb(230, 180, 70);
const BG: Color32 = Color32::from_rgb(18, 16, 14);
const PANEL: Color32 = Color32::from_rgb(28, 25, 22);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Overview,
    Runes,
    Upgrade,
    Craft,
    Loot,
    Uniques,
    Items,
    Other,
    Profiles,
    Build,
    Setup,
}
const TABS: &[(Tab, &str)] = &[
    (Tab::Overview, "Overview"),
    (Tab::Runes, "Runes"),
    (Tab::Upgrade, "Upgrade"),
    (Tab::Craft, "Crafting"),
    (Tab::Loot, "Loot"),
    (Tab::Uniques, "Uniques"),
    (Tab::Items, "Items"),
    (Tab::Other, "Bosses · Mercs · MF"),
    (Tab::Profiles, "Presets"),
    (Tab::Build, "Build"),
    (Tab::Setup, "Setup"),
];

#[derive(Clone, Debug, PartialEq)]
enum Action {
    SaveBuild,
    Save,
    DryRun,
    Check,
    Revert,
    RestoreBackup,
    Quit,
    Builtin(usize),
    LoadProfile(String),
    SaveProfile,
    DetectGame,
    UseGameDir(PathBuf),
    IncludeAll,
    ExcludeAll,
    ToggleFullscreen,
    OpenModFolder,
    Make(Stone, u32),
    Downgrade(Stone),
    SwitchStash,
}

#[derive(Clone, Copy, PartialEq)]
enum JobKind {
    Build,
    DryRun,
    Check,
}

#[derive(Clone)]
enum Row {
    UiScale,
    Header(String),
    Info(String, Color32),
    Field(&'static Field),
    Exclude(String),
    ProfileName,
    /// A rune or gem to make: how many are in the stash, how many can be made.
    Make { stone: Stone, have: u32, max: u32 },
    /// A rune in the stash (`have` of them) that can become one of the next lower rune.
    Downgrade { from: Stone, to: Stone, have: u32 },
    Action { action: Action, label: String, help: String },
    /// Everything on the Crafting tab, see craft_tab.rs.
    Craft(CRow),
}

impl Row {
    fn focusable(&self) -> bool {
        match self {
            Row::Header(_) | Row::Info(..) => false,
            Row::Craft(c) => c.focusable(),
            _ => true,
        }
    }
    fn act(action: Action, label: impl Into<String>, help: impl Into<String>) -> Row {
        Row::Action { action, label: label.into(), help: help.into() }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum EditTarget {
    Field(&'static Field),
    ProfileName,
}

#[derive(Clone, Copy, PartialEq)]
enum Click {
    Accept,
    Left,
    Right,
}

pub struct Options {
    pub root: Option<PathBuf>,
    pub fullscreen: bool,
    /// Running on a Steam Deck / under gamescope.
    pub deck: bool,
}

pub struct TunerApp {
    root: PathBuf,
    settings: Option<Settings>,
    load_error: Option<String>,
    chase: Vec<String>,
    input: Input,
    runner: Runner,
    tab: usize,
    focus: [usize; TABS.len()],
    scroll_to_focus: bool,
    editing: Option<EditTarget>,
    edit_buf: String,
    edit_started: bool,
    profile_name: String,
    profiles: Vec<String>,
    detected: Option<Vec<PathBuf>>,
    toast: Option<(String, Color32, Instant)>,
    confirm: Option<(Action, String, Instant)>,
    fullscreen: bool,
    version_lines: Vec<(bool, String)>,
    pending_version_check: bool,
    status_cache: Option<(Instant, Status)>,
    allow_close: bool,
    nudge: Option<(&'static str, &'static str, f32, Instant)>,
    /// D-pad focus is on the tab bar (Up from the first row) instead of the list.
    bar_focus: bool,
    /// UI size in percent (Setup tab), saved in .tuner-ui next to settings.toml.
    ui_scale: i64,
    deck: bool,
    stash: Result<Stash, String>,
    /// When the stash file was last looked at, and with which save folder setting.
    stash_seen: Option<(Instant, String)>,
    hardcore: bool,
    /// How many to make of the row it was last changed on.
    make_n: Option<(Stone, u32)>,
    /// By item code.
    icons: HashMap<String, Option<egui::TextureHandle>>,
    craft: CraftUi,
}

/// The shared stash as shown on the Upgrade tab.
struct Stash {
    file: PathBuf,
    mtime: Option<SystemTime>,
    bytes: Vec<u8>,
    stock: Stock,
    /// Everything stacked on that page by item code, keys and other materials too.
    counts: BTreeMap<String, u32>,
    /// (stone, how many can be made), highest first: runes, then gems.
    runes: Vec<(Stone, u32)>,
    gems: Vec<(Stone, u32)>,
    /// There is a stash for the other mode (softcore/hardcore) too.
    other: bool,
}

#[derive(Clone)]
struct Status {
    game_ok: bool,
    tables_ok: bool,
}

impl TunerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: Options) -> Self {
        setup_style(&cc.egui_ctx);
        let root = runner::find_root(opts.root).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let (settings, load_error) = match Settings::load(&root.join("settings.toml")) {
            Ok(s) => (Some(s), None),
            Err(e) => (
                None,
                Some(format!(
                    "{e}\n\nPut the tuner in the d2r-sp-tuned folder (next to build.py and settings.toml) or start it with --root <folder>."
                )),
            ),
        };
        let chase = schema::chase_uniques();
        let profiles = settings::list_profiles(&root);
        let root_for_scale = root.clone();
        let n = profiles.len();
        let mut app = Self {
            root,
            settings,
            load_error,
            chase,
            input: Input::new(opts.deck),
            runner: Runner::new(),
            tab: 0,
            focus: [0; TABS.len()],
            scroll_to_focus: true,
            editing: None,
            edit_buf: String::new(),
            edit_started: false,
            profile_name: format!("My profile {}", n + 1),
            profiles,
            detected: None,
            toast: None,
            confirm: None,
            fullscreen: opts.fullscreen,
            version_lines: Vec::new(),
            pending_version_check: false,
            status_cache: None,
            allow_close: false,
            nudge: None,
            bar_focus: false,
            ui_scale: load_ui_scale(&root_for_scale),
            deck: opts.deck,
            stash: Err(String::new()),
            stash_seen: None,
            hardcore: false,
            make_n: None,
            icons: HashMap::new(),
            craft: CraftUi::new(&root_for_scale),
        };
        // Version check on start: is the built mod still current for the installed game?
        if app.settings.is_some() && app.status().game_ok {
            let job = app.job(JobKind::Check);
            app.runner.start("Version check", cc.egui_ctx.clone(), job);
            app.pending_version_check = true;
        }
        app
    }

    fn tab(&self) -> Tab {
        TABS[self.tab].0
    }

    fn toast(&mut self, msg: impl Into<String>, color: Color32) {
        self.toast = Some((msg.into(), color, Instant::now()));
    }

    fn status(&mut self) -> Status {
        if let Some((t, s)) = &self.status_cache {
            if t.elapsed() < Duration::from_millis(1500) {
                return s.clone();
            }
        }
        let s = match &self.settings {
            None => Status { game_ok: false, tables_ok: false },
            Some(st) => {
                let game = PathBuf::from(st.get_str(schema::field("", "game_dir")));
                let excel = self.root.join(st.get_str(schema::field("", "vanilla_excel")));
                Status {
                    game_ok: game.is_dir(),
                    tables_ok: excel.join("treasureclassex.txt").is_file(),
                }
            }
        };
        self.status_cache = Some((Instant::now(), s.clone()));
        s
    }

    // --------------------------------------------------------------- upgrades
    /// Reads the shared stash when the tab opens and again whenever the file changes.
    fn refresh_stash(&mut self) {
        let savepath = self.settings.as_ref().map(|s| s.get_str(schema::field("", "savepath"))).unwrap_or_default();
        if let Some((t, sp)) = &self.stash_seen {
            if *sp == savepath && t.elapsed() < Duration::from_secs(2) {
                return;
            }
            let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            if *sp == savepath && self.stash.as_ref().is_ok_and(|s| s.mtime.is_some() && s.mtime == mtime(&s.file)) {
                self.stash_seen = Some((Instant::now(), savepath));
                return;
            }
        }
        self.stash = load_stash(&savepath, self.hardcore);
        self.stash_seen = Some((Instant::now(), savepath));
    }

    fn make_count(&self, stone: Stone, max: u32) -> u32 {
        match self.make_n {
            Some((s, n)) if s == stone => n.clamp(1, max.max(1)),
            _ => 1,
        }
    }

    fn make(&mut self, stone: Stone, n: u32) {
        let Ok(st) = &self.stash else { return };
        let backups = self.root.join(".tuner-backups").join("stash");
        match upgrade::apply(&st.file, &st.bytes, stone, n, &backups) {
            Ok(p) => self.toast(format!("Made {n}x {} from {}", stone.name(), upgrade::list(&p.uses)), GOOD),
            Err(e) => self.toast(e, BAD),
        }
        self.make_n = None;
        self.stash_seen = None;
    }

    fn downgrade(&mut self, from: Stone) {
        let (Ok(st), Some(to)) = (&self.stash, from.downgrade()) else { return };
        let backups = self.root.join(".tuner-backups").join("stash");
        match upgrade::apply_downgrade(&st.file, &st.bytes, from, &backups) {
            Ok(_) => self.toast(format!("Downgraded 1x {} to 1x {}", from.name(), to.name()), GOOD),
            Err(e) => self.toast(e, BAD),
        }
        self.stash_seen = None;
    }

    /// Is the stack of this stone at the limit?
    fn stack_full(&self, stone: Stone) -> bool {
        self.stash.as_ref().is_ok_and(|st| st.stock.get(&stone).is_some_and(|n| *n >= upgrade::MAX_STACK))
    }

    /// The game's own icon for an item code, if it was extracted to reference/.
    fn icon(&mut self, ctx: &egui::Context, code: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.icons.get(code) {
            return t.clone();
        }
        let dir = self.root.join("reference/data/hd/global/ui/items");
        let files = match Stone::from_code(code) {
            Some(s) => vec![format!("misc/{}", s.icon_path())],
            None => self.craft.icon_files(code),
        };
        let tex = files.iter().find_map(|f| std::fs::read(dir.join(f)).ok()).and_then(|bytes| {
            let (w, h, px) = upgrade::decode_sprite(&bytes)?;
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], px);
            Some(ctx.load_texture(code, img, egui::TextureOptions::LINEAR))
        });
        self.icons.insert(code.to_string(), tex.clone());
        tex
    }

    /// Icon at `x` (left edge), then the amount; with the name when there is no icon. Returns the new x.
    fn draw_stone(&mut self, p: &egui::Painter, x: f32, cy: f32, stone: Stone, n: &str, col: Color32) -> f32 {
        let (mut x, mut text) = (x, format!("{n} {}", stone.name()));
        if let Some(t) = self.icon(p.ctx(), &stone.code()) {
            let r = egui::Rect::from_min_size(egui::pos2(x, cy - 17.0), Vec2::splat(34.0));
            draw_icon(p, &t, r);
            x += 36.0;
            text = n.to_string();
        }
        p.text(egui::pos2(x, cy), Align2::LEFT_CENTER, text, FontId::proportional(17.0), col).right() + 12.0
    }

    // ------------------------------------------------------------------ rows
    fn rows(&mut self) -> Vec<Row> {
        let mut r = Vec::new();
        if self.settings.is_none() {
            r.push(Row::Info(self.load_error.clone().unwrap_or_default(), BAD));
            r.push(Row::act(Action::Quit, "Quit", "Close the tuner."));
            return r;
        }
        let st = self.status();
        if self.tab() == Tab::Upgrade {
            self.refresh_stash();
        }
        if self.tab() == Tab::Craft {
            self.craft_rows(&mut r);
            return r;
        }
        let s = self.settings.as_ref().unwrap();
        let save_risk = (s.get_bool(schema::field("stash", "enabled")) || s.get_bool(schema::field("cube", "enabled")))
            && s.get_str(schema::field("", "savepath")) == "../";
        const SAVE_RISK: &str = "Bigger stash/cube use your normal saves (Save folder \"../\"): items in the extra space can be lost if those characters are opened in the vanilla game or with the part off. Empty it first, or set Save folder to SPTuned/.";
        let part_fields = |r: &mut Vec<Row>, section: &str| {
            for f in schema::FIELDS.iter().filter(|f| f.section == section) {
                r.push(Row::Field(f));
            }
        };
        match self.tab() {
            Tab::Overview => {
                if !st.game_ok {
                    r.push(Row::Info("Game folder not found. Set it on the Setup tab (Detect finds Proton installs on the Deck).".into(), BAD));
                }
                if !st.tables_ok {
                    r.push(Row::Info("Vanilla tables missing (reference/). Extract them with tools/casc_extract.py, or copy the reference/ folder from your PC.".into(), BAD));
                }
                if self.input.deck && self.input.pad_name.is_none() {
                    r.push(Row::Info(
                        "No gamepad seen: Steam is sending keyboard keys for this app, so LT/RT can't switch tabs. Fix: press the STEAM button → Controller settings → Current layout → Templates → Gamepad → Apply. Until then: Up from the first row reaches the tabs.".into(),
                        WARN,
                    ));
                }
                for (ok, line) in &self.version_lines {
                    r.push(Row::Info(line.clone(), if *ok { GOOD } else { WARN }));
                }
                if save_risk {
                    r.push(Row::Info(SAVE_RISK.into(), BAD));
                }
                r.push(Row::Header("Parts".into()));
                for (section, _) in schema::PARTS {
                    r.push(Row::Field(schema::field(section, "enabled")));
                    if schema::FIELDS.iter().any(|f| f.section == *section && f.key == "preset") {
                        r.push(Row::Field(schema::field(section, "preset")));
                    }
                }
                r.push(Row::Field(schema::field("mercs", "revive_cost_fraction")));
                r.push(Row::Field(schema::field("base_mf", "magic_find")));
                r.push(Row::Field(schema::field("perfect", "affix_tiers")));
                r.push(Row::Header("Apply".into()));
                r.push(Row::act(Action::SaveBuild, "Save & build mod", "Write settings.toml and rebuild the mod into the game folder. Start button does this from any tab."));
            }
            Tab::Runes => part_fields(&mut r, "runes"),
            Tab::Upgrade => match &self.stash {
                Err(e) => {
                    r.push(Row::Info(e.clone(), WARN));
                    if self.hardcore {
                        r.push(Row::act(Action::SwitchStash, "Back to the softcore stash", "Each mode has its own shared stash."));
                    }
                }
                Ok(sh) => {
                    r.push(Row::Info(
                        format!(
                            "{} shared stash. Close D2R before you upgrade. Costs are the same as in the Horadric Cube.",
                            if self.hardcore { "Hardcore" } else { "Softcore" }
                        ),
                        DIM,
                    ));
                    let mut group = |title: &str, v: &[(Stone, u32)], can: bool| {
                        let rows: Vec<_> = v.iter().filter(|(_, max)| (*max > 0) == can).collect();
                        if !rows.is_empty() {
                            r.push(Row::Header(title.into()));
                        }
                        for (stone, max) in rows {
                            let have = sh.stock.get(stone).copied().unwrap_or(0);
                            r.push(Row::Make { stone: *stone, have, max: *max });
                        }
                    };
                    group("Runes you can make", &sh.runes, true);
                    group("Gems you can make", &sh.gems, true);
                    group("Runes you can't make yet (have / needed)", &sh.runes, false);
                    if sh.other {
                        let to = if self.hardcore { "softcore" } else { "hardcore" };
                        r.push(Row::act(Action::SwitchStash, format!("Switch to the {to} stash"), "Each mode has its own shared stash."));
                    }
                    // highest first, like the lists above
                    let down: Vec<_> = sh.stock.iter().rev().filter_map(|(s, n)| Some((*s, s.downgrade()?, *n))).collect();
                    if !down.is_empty() {
                        r.push(Row::Header("Downgrade a rune (1 becomes 1 of the next lower)".into()));
                    }
                    for (from, to, have) in down {
                        r.push(Row::Downgrade { from, to, have });
                    }
                }
            },
            Tab::Craft => {} // above
            Tab::Loot => part_fields(&mut r, "loot"),
            Tab::Uniques => {
                part_fields(&mut r, "uniques");
                let excluded = s.get_list("uniques", "exclude");
                let inn = self.chase.iter().filter(|n| !excluded.contains(n)).count();
                r.push(Row::Header(format!("Chase list: {inn} of {} in", self.chase.len())));
                if self.chase.is_empty() {
                    
                }
                r.push(Row::act(Action::IncludeAll, "Include all", "Clear the exclude list: every chase unique gets its extra roll."));
                r.push(Row::act(Action::ExcludeAll, "Exclude all", "Exclude every chase unique (only Extra uniques stay)."));
                for n in &self.chase {
                    r.push(Row::Exclude(n.clone()));
                }
            }
            Tab::Items => {
                r.push(Row::Header("Perfect rolls".into()));
                part_fields(&mut r, "perfect");
                r.push(Row::Header("Item level".into()));
                part_fields(&mut r, "item_level");
                r.push(Row::Header("Stash & cube".into()));
                if save_risk {
                    r.push(Row::Info(SAVE_RISK.into(), BAD));
                }
                part_fields(&mut r, "stash");
                part_fields(&mut r, "cube");
            }
            Tab::Other => {
                r.push(Row::Header("Bosses".into()));
                part_fields(&mut r, "bosses");
                r.push(Row::Header("Mercenaries".into()));
                part_fields(&mut r, "mercs");
                r.push(Row::Header("Base Magic Find".into()));
                part_fields(&mut r, "base_mf");
            }
            Tab::Profiles => {
                r.push(Row::Header("Whole-mod presets (sets every part)".into()));
                for (i, p) in schema::BUILTIN_PROFILES.iter().enumerate() {
                    r.push(Row::act(Action::Builtin(i), p.name, p.help));
                }
                r.push(Row::Header("Your profiles".into()));
                r.push(Row::ProfileName);
                r.push(Row::act(Action::SaveProfile, "Save current as profile", "Saves every part's settings (not the game folder) to profiles/<name>.toml. Same name overwrites."));
                if self.profiles.is_empty() {
                    r.push(Row::Info("No saved profiles yet.".into(), DIM));
                }
                for p in &self.profiles {
                    r.push(Row::act(Action::LoadProfile(p.clone()), p.clone(), "A loads this profile, X deletes it."));
                }
            }
            Tab::Build => {
                r.push(Row::act(Action::SaveBuild, "Save & build mod", "Write settings.toml and build the mod into the game folder."));
                r.push(Row::act(Action::DryRun, "Dry run", "Save, then show what the build would change without writing the mod."));
                r.push(Row::act(Action::Check, "Check game version", "Is the built mod still current for the installed game?"));
                r.push(Row::act(Action::OpenModFolder, "Open mod folder", "Show the built mod folder in the file manager (Desktop Mode on the Deck)."));
                r.push(Row::act(Action::Save, "Save only", "Write settings.toml without building."));
                r.push(Row::act(Action::Revert, "Revert unsaved changes", "Reload settings.toml from disk."));
                let n = s.backup_count();
                r.push(Row::act(
                    Action::RestoreBackup,
                    format!("Undo last save ({n} backups)"),
                    "Load the settings from before the last save (kept in .tuner-backups/). Save to make it stick.",
                ));
                r.push(Row::act(Action::Quit, "Quit", "Close the tuner."));
            }
            Tab::Setup => {
                for f in schema::FIELDS.iter().filter(|f| f.section.is_empty()) {
                    r.push(Row::Field(f));
                }
                r.push(Row::act(Action::DetectGame, "Detect game folder", "Look for D2R in the usual Windows folders and in Steam Proton prefixes (compatdata), including SD cards."));
                if let Some(found) = &self.detected {
                    if found.is_empty() {
                        r.push(Row::Info("No D2R install found. Type the path instead (Steam+X opens the keyboard).".into(), WARN));
                    }
                    for p in found {
                        r.push(Row::act(Action::UseGameDir(p.clone()), format!("Use {}", p.display()), "Set this as the game folder."));
                    }
                }
                r.push(Row::UiScale);
                r.push(Row::act(
                    Action::ToggleFullscreen,
                    if self.fullscreen { "Windowed mode" } else { "Fullscreen" },
                    "Switch between fullscreen and a window (F11).",
                ));
                r.push(Row::Header("Info".into()));
                r.push(Row::Info(format!("Repo: {}", self.root.display()), DIM));
                r.push(Row::Info("Build: built into the app, no Python needed".into(), DIM));
                r.push(Row::Info(
                    match (&self.input.pad_name.clone(), self.input.has_gamepad_support()) {
                        (Some(n), _) => format!("Controller: {n}"),
                        (None, true) => "Controller: none connected".into(),
                        (None, false) => "Controller support unavailable on this system".into(),
                    },
                    DIM,
                ));
                r.push(Row::Info(
                    format!("Last button: {}", self.input.last_button.as_deref().unwrap_or("none yet")),
                    DIM,
                ));
                for b in self.input.backends.clone() {
                    r.push(Row::Info(format!("Input {b}"), DIM));
                }
            }
        }
        r
    }

    // --------------------------------------------------------------- editing
    fn adjust(&mut self, f: &'static Field, dir: i64, big: bool) {
        let Some(s) = self.settings.as_mut() else { return };
        if f.custom_only && s.preset(f.section) != "custom" {
            s.make_custom(f.section);
            let name = schema::PARTS.iter().find(|p| p.0 == f.section).map(|p| p.1).unwrap_or(f.section);
            self.toast(format!("{name} switched to custom (starting from the preset's values)"), WARN);
        }
        if !matches!(f.kind, Kind::Bool { .. }) {
            self.nudge = Some((f.section, f.key, dir.signum() as f32, Instant::now()));
        }
        let s = self.settings.as_mut().unwrap();
        match f.kind {
            Kind::Bool { .. } => {
                let v = !s.get_bool(f);
                s.set(f.section, f.key, v);
            }
            Kind::Choice { options, .. } => {
                let cur = s.get_str(f);
                let n = options.len() as i64;
                let i = match options.iter().position(|o| *o == cur) {
                    Some(i) => (i as i64 + dir).rem_euclid(n),
                    None => 0,
                };
                s.set(f.section, f.key, options[i as usize]);
            }
            Kind::Int { min, max, step, big: b, .. } => {
                let v = (s.get_int(f) + dir * if big { b } else { step }).clamp(min, max);
                s.set(f.section, f.key, v);
            }
            Kind::Float { min, max, step, big: b, decimals, .. } => {
                let p = 10f64.powi(decimals as i32);
                let v = s.get_float(f) + dir as f64 * if big { b } else { step };
                let v = ((v * p).round() / p).clamp(min, max);
                s.set(f.section, f.key, v);
            }
            Kind::Text { .. } | Kind::StrList => {}
        }
    }

    fn reset_field(&mut self, f: &'static Field) {
        let Some(s) = self.settings.as_mut() else { return };
        if f.custom_only {
            let preset = s.preset(f.section);
            if preset != "custom" {
                return;
            }
        }
        match f.kind {
            Kind::Bool { default } => s.set(f.section, f.key, default),
            Kind::Choice { default, .. } | Kind::Text { default } => s.set(f.section, f.key, default),
            Kind::Int { default, .. } => s.set(f.section, f.key, default),
            Kind::Float { default, .. } => s.set(f.section, f.key, default),
            Kind::StrList => s.set_list(f.section, f.key, &[]),
        }
        self.toast(format!("{} reset to default", f.label), DIM);
    }

    fn toggle_exclude(&mut self, name: &str) {
        let Some(s) = self.settings.as_mut() else { return };
        let mut ex = s.get_list("uniques", "exclude");
        if let Some(i) = ex.iter().position(|n| n == name) {
            ex.remove(i);
        } else {
            ex.push(name.to_string());
        }
        s.set_list("uniques", "exclude", &ex);
    }

    fn begin_edit(&mut self, t: EditTarget) {
        self.edit_buf = match t {
            EditTarget::ProfileName => self.profile_name.clone(),
            EditTarget::Field(f) => {
                let s = self.settings.as_ref().unwrap();
                match f.kind {
                    Kind::StrList => s.get_list(f.section, f.key).join(", "),
                    _ => s.get_str(f),
                }
            }
        };
        self.editing = Some(t);
        self.edit_started = true;
    }

    fn commit_edit(&mut self) {
        let Some(t) = self.editing.take() else { return };
        let text = self.edit_buf.trim().to_string();
        match t {
            EditTarget::ProfileName => self.profile_name = settings::safe_profile_name(&text),
            EditTarget::Field(f) => {
                let s = self.settings.as_mut().unwrap();
                if let Kind::StrList = f.kind {
                    let items: Vec<String> =
                        text.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                    s.set_list(f.section, f.key, &items);
                } else {
                    s.set(f.section, f.key, text.as_str());
                }
                self.status_cache = None;
            }
        }
    }

    // --------------------------------------------------------------- actions
    fn confirm_or(&mut self, a: &Action, prompt: &str) -> bool {
        if let Some((c, _, t)) = &self.confirm {
            if c == a && t.elapsed() < Duration::from_secs(5) {
                self.confirm = None;
                return true;
            }
        }
        self.confirm = Some((a.clone(), prompt.to_string(), Instant::now()));
        false
    }

    fn save(&mut self) -> bool {
        let Some(s) = self.settings.as_mut() else { return false };
        match s.save() {
            Ok(()) => true,
            Err(e) => {
                self.toast(e, BAD);
                false
            }
        }
    }

    /// A background build job on the saved settings.toml.
    fn job(&self, kind: JobKind) -> runner::Job {
        let root = self.root.clone();
        let settings = root.join("settings.toml");
        Box::new(move |log: &mut dyn FnMut(&str)| {
            let res = match kind {
                JobKind::Build | JobKind::DryRun => {
                    let opts = crate::build::Opts { dry_run: kind == JobKind::DryRun, no_check: false };
                    crate::build::run(&root, &settings, opts, log).map(|_| 0)
                }
                JobKind::Check => crate::build::check(&root, &settings).map(|(ok, lines)| {
                    for l in &lines {
                        log(l);
                    }
                    if ok { 0 } else { 1 }
                }),
            };
            res.unwrap_or_else(|e| {
                log(&format!("ERROR: {e}"));
                1
            })
        })
    }

    fn run_build(&mut self, ctx: &egui::Context, kind: JobKind, what: &str) {
        if self.runner.busy() {
            self.toast("A build is already running", WARN);
            return;
        }
        if !self.save() {
            return;
        }
        let job = self.job(kind);
        self.runner.start(what, ctx.clone(), job);
        self.goto_tab(Tab::Build);
    }

    fn goto_tab(&mut self, t: Tab) {
        if let Some(i) = TABS.iter().position(|x| x.0 == t) {
            self.tab = i;
            self.scroll_to_focus = true;
        }
    }

    fn do_action(&mut self, a: Action, ctx: &egui::Context) {
        match a.clone() {
            Action::SaveBuild => self.run_build(ctx, JobKind::Build, "Build"),
            Action::DryRun => self.run_build(ctx, JobKind::DryRun, "Dry run"),
            Action::Check => {
                let job = self.job(JobKind::Check);
                if self.runner.start("Version check", ctx.clone(), job) {
                    self.pending_version_check = true;
                }
            }
            Action::OpenModFolder => {
                let dir = crate::build::mod_dir(&self.root.join("settings.toml"));
                match dir {
                    Some(d) if d.is_dir() => {
                        if let Err(e) = runner::open_folder(&d) {
                            self.toast(e, BAD);
                        }
                    }
                    Some(d) => self.toast(format!("No mod built yet in {}", d.display()), WARN),
                    None => self.toast("Set the game folder first", WARN),
                }
            }
            Action::Save => {
                if self.save() {
                    self.toast("Saved settings.toml", GOOD);
                }
            }
            Action::Revert => {
                if let Some(s) = self.settings.as_mut() {
                    match s.reload() {
                        Ok(()) => self.toast("Reloaded settings.toml", DIM),
                        Err(e) => self.toast(e, BAD),
                    }
                }
            }
            Action::RestoreBackup => {
                if let Some(s) = self.settings.as_mut() {
                    match s.restore_latest_backup() {
                        Ok(()) => self.toast("Loaded the last backup. Save or build to keep it.", WARN),
                        Err(e) => self.toast(e, BAD),
                    }
                }
            }
            Action::Quit => {
                if self.settings.as_ref().is_some_and(|s| s.dirty())
                    && !self.confirm_or(&a, "Unsaved changes. Press A again to quit without saving.")
                {
                    return;
                }
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::Builtin(i) => {
                let p = &schema::BUILTIN_PROFILES[i];
                if let Some(s) = self.settings.as_mut() {
                    s.apply_builtin(p);
                }
                self.toast(format!("Loaded \"{}\". Press Start to save & build.", p.name), GOOD);
            }
            Action::LoadProfile(name) => {
                let path = settings::profiles_dir(&self.root).join(format!("{name}.toml"));
                let res = std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|t| self.settings.as_mut().unwrap().apply_profile_text(&t));
                match res {
                    Ok(()) => {
                        self.profile_name = name.clone();
                        self.toast(format!("Loaded \"{name}\". Press Start to save & build."), GOOD);
                    }
                    Err(e) => self.toast(e, BAD),
                }
            }
            Action::SaveProfile => {
                let name = settings::safe_profile_name(&self.profile_name);
                let dir = settings::profiles_dir(&self.root);
                let text = self.settings.as_ref().unwrap().profile_text();
                let res = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(format!("{name}.toml")), text));
                match res {
                    Ok(()) => {
                        self.profiles = settings::list_profiles(&self.root);
                        self.toast(format!("Saved profile \"{name}\""), GOOD);
                    }
                    Err(e) => self.toast(format!("Couldn't save profile: {e}"), BAD),
                }
            }
            Action::DetectGame => {
                let found = runner::detect_game_dirs();
                if found.len() == 1 {
                    self.set_game_dir(&found[0]);
                }
                self.toast(
                    match found.len() {
                        0 => "No D2R install found".to_string(),
                        1 => format!("Game folder set to {}", found[0].display()),
                        n => format!("Found {n} installs, pick one"),
                    },
                    if found.is_empty() { WARN } else { GOOD },
                );
                self.detected = Some(found);
            }
            Action::UseGameDir(p) => {
                self.set_game_dir(&p);
                self.toast(format!("Game folder set to {}", p.display()), GOOD);
            }
            Action::IncludeAll => {
                if let Some(s) = self.settings.as_mut() {
                    s.set_list("uniques", "exclude", &[]);
                }
            }
            Action::ExcludeAll => {
                let all = self.chase.clone();
                if let Some(s) = self.settings.as_mut() {
                    s.set_list("uniques", "exclude", &all);
                }
            }
            Action::Make(stone, n) => {
                if self.confirm_or(&a, "Press A again to make it") {
                    self.make(stone, n);
                }
            }
            Action::Downgrade(from) => {
                if self.confirm_or(&a, "Press A again to downgrade") {
                    self.downgrade(from);
                }
            }
            Action::SwitchStash => {
                self.hardcore = !self.hardcore;
                self.stash_seen = None;
            }
            Action::ToggleFullscreen => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
        }
    }

    fn delete_profile(&mut self, name: &str) {
        let a = Action::LoadProfile(name.to_string());
        if !self.confirm_or(&a, &format!("Press X again to delete \"{name}\".")) {
            return;
        }
        let path = settings::profiles_dir(&self.root).join(format!("{name}.toml"));
        match std::fs::remove_file(path) {
            Ok(()) => self.toast(format!("Deleted \"{name}\""), DIM),
            Err(e) => self.toast(format!("Couldn't delete: {e}"), BAD),
        }
        self.profiles = settings::list_profiles(&self.root);
    }

    fn set_game_dir(&mut self, p: &Path) {
        let mut s = p.display().to_string();
        if cfg!(windows) {
            s = s.replace('\\', "/");
        }
        if let Some(st) = self.settings.as_mut() {
            st.set("", "game_dir", s.as_str());
        }
        self.status_cache = None;
    }

    /// One input on the focused row.
    fn row_input(&mut self, row: &Row, a: Act, ctx: &egui::Context) {
        match row {
            Row::Field(f) => match a {
                Act::Left => self.adjust(f, -1, false),
                Act::Right => self.adjust(f, 1, false),
                Act::BigLeft => self.adjust(f, -1, true),
                Act::BigRight => self.adjust(f, 1, true),
                Act::Accept => match f.kind {
                    Kind::Bool { .. } | Kind::Choice { .. } => self.adjust(f, 1, false),
                    Kind::Text { .. } | Kind::StrList => self.begin_edit(EditTarget::Field(f)),
                    _ => {}
                },
                Act::Reset => self.reset_field(f),
                _ => {}
            },
            Row::Exclude(n) => match a {
                Act::Left | Act::Right | Act::Accept => self.toggle_exclude(n),
                Act::Reset => {
                    if self.settings.as_ref().is_some_and(|s| s.get_list("uniques", "exclude").contains(n)) {
                        self.toggle_exclude(n);
                    }
                }
                _ => {}
            },
            Row::ProfileName => {
                if a == Act::Accept {
                    self.begin_edit(EditTarget::ProfileName);
                }
            }
            Row::UiScale => {
                let step = match a {
                    Act::Left => -10,
                    Act::Right => 10,
                    Act::BigLeft => -20,
                    Act::BigRight => 20,
                    Act::Reset => 100 - self.ui_scale,
                    _ => 0,
                };
                if step != 0 {
                    self.ui_scale = (self.ui_scale + step).clamp(60, 250);
                    self.nudge = Some(("", "ui_scale", step.signum() as f32, Instant::now()));
                    save_ui_scale(&self.root, self.ui_scale);
                }
            }
            Row::Make { stone, max, .. } => {
                let n = self.make_count(*stone, *max) as i64;
                let to = match a {
                    Act::Left => n - 1,
                    Act::Right => n + 1,
                    Act::BigLeft => n - 5,
                    Act::BigRight => n + 5,
                    Act::Reset => 1,
                    Act::Accept if *max > 0 => {
                        self.do_action(Action::Make(*stone, n as u32), ctx);
                        return;
                    }
                    _ => return,
                };
                self.make_n = Some((*stone, to.clamp(1, (*max).max(1) as i64) as u32));
            }
            Row::Downgrade { from, to, .. } => {
                if a == Act::Accept && !self.stack_full(*to) {
                    self.do_action(Action::Downgrade(*from), ctx);
                }
            }
            Row::Action { action, .. } => match a {
                Act::Accept => self.do_action(action.clone(), ctx),
                Act::Delete => {
                    if let Action::LoadProfile(n) = action {
                        self.delete_profile(&n.clone());
                    }
                }
                _ => {}
            },
            Row::Craft(c) => self.craft_input(c, a),
            Row::Header(_) | Row::Info(..) => {}
        }
    }

    // -------------------------------------------------------------- drawing
    /// Horizontal kick of a value that just changed: 6 px easing back to 0 over 120 ms.
    fn nudge_offset(&self, section: &str, key: &str) -> f32 {
        match self.nudge {
            Some((s, k, dir, t)) if s == section && k == key => {
                let x = 1.0 - (t.elapsed().as_secs_f32() / 0.12).min(1.0);
                dir * 6.0 * x * x
            }
            _ => 0.0,
        }
    }

    fn value_text(&self, f: &Field) -> (String, Color32, bool) {
        let s = self.settings.as_ref().unwrap();
        if f.custom_only {
            let preset = s.preset(f.section);
            if preset != "custom" {
                let v = match schema::preset_value(f.section, &preset, f.key) {
                    Some(PVal::B(b)) => on_off(b).to_string(),
                    Some(PVal::I(i)) => i.to_string(),
                    Some(PVal::F(x)) => fmt_float(x, f),
                    None => "-".into(),
                };
                return (format!("{v}  ({preset})"), DIM, true);
            }
        }
        match f.kind {
            Kind::Bool { .. } => {
                let b = s.get_bool(f);
                (on_off(b).into(), if b { GOOD } else { DIM }, false)
            }
            Kind::Choice { .. } => (s.get_str(f), ACCENT, true),
            Kind::Int { .. } => (s.get_int(f).to_string(), TEXT, true),
            Kind::Float { .. } => (fmt_float(s.get_float(f), f), TEXT, true),
            Kind::Text { .. } => {
                let v = s.get_str(f);
                if v.is_empty() { ("(empty)".into(), DIM, false) } else { (v, TEXT, false) }
            }
            Kind::StrList => {
                let v = s.get_list(f.section, f.key);
                if v.is_empty() { ("(none)".into(), DIM, false) } else { (v.join(", "), TEXT, false) }
            }
        }
    }

    fn help_for(&self, row: &Row) -> String {
        match row {
            Row::Field(f) => {
                let mut h = f.help.to_string();
                if f.custom_only {
                    if let Some(s) = &self.settings {
                        if s.preset(f.section) != "custom" {
                            h.push_str("  Changing it switches this part to custom.");
                        }
                    }
                }
                h
            }
            Row::Exclude(_) => "IN: this unique gets the extra roll. A toggles it (written to uniques.exclude).".into(),
            Row::ProfileName => "Name for Save current as profile. A to edit (Steam+X opens the keyboard on the Deck).".into(),
            Row::UiScale => if self.deck {
                "Size of everything on screen. 100% fills the Deck's 1280x800 screen; on a TV it scales up to match. Saved for next time.".into()
            } else {
                "Size of everything on screen (100% = system scale). Saved for next time.".into()
            },
            Row::Make { stone, max, .. } => {
                let Ok(st) = &self.stash else { return String::new() };
                let n = self.make_count(*stone, *max);
                let p = upgrade::plan(&st.stock, *stone, n);
                if !p.short && *max > 0 {
                    let steps = if p.steps == 1 { "1 cube step".into() } else { format!("{} cube steps", p.steps) };
                    format!("Make {n}x {} from {} ({steps}). Left/right: how many. A: make.", stone.name(), upgrade::list(&p.uses))
                } else if !p.short {
                    format!("The {} stack is full ({}).", stone.name(), upgrade::MAX_STACK)
                } else {
                    let parts = recipe_parts(*stone);
                    format!("1x {} takes {}. You don't have enough yet, even counting lower runes and gems.", stone.name(), upgrade::list(&parts))
                }
            }
            Row::Downgrade { to, .. } if self.stack_full(*to) => {
                format!("The {} stack is full ({}).", to.name(), upgrade::MAX_STACK)
            }
            Row::Downgrade { from, to, .. } => {
                let (from, to) = (from.name(), to.name());
                format!("Turn 1x {from} into 1x {to}. You lose the difference: making {from} again costs the full recipe. A: downgrade.")
            }
            Row::Action { help, .. } => help.clone(),
            Row::Craft(c) => self.craft_help(c),
            _ => String::new(),
        }
    }

    /// Draws one row; returns a click on it, if any.
    fn draw_row(&mut self, ui: &mut egui::Ui, row: &Row, focused: bool) -> (egui::Rect, Option<Click>) {
        let w = ui.available_width();
        match row {
            Row::Header(t) => {
                ui.add_space(8.0);
                ui.label(RichText::new(t.to_uppercase()).color(ACCENT).size(17.0).strong());
                ui.add_space(2.0);
                return (ui.min_rect(), None);
            }
            Row::Info(t, c) => {
                let r = egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.set_width(w - 28.0);
                        ui.label(RichText::new(t).color(*c).size(19.0));
                    });
                return (r.response.rect, None);
            }
            _ => {}
        }
        if let Row::Craft(c) = row {
            let (rect, resp, numeric) = self.draw_craft(ui, c, focused);
            return (rect, self.click_of(rect, &resp, numeric));
        }
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, ROW_H), Sense::click());
        let p = ui.painter_at(rect);
        // the focused row's highlight is drawn (and slides) in the list, see ui()
        if !focused && resp.hovered() {
            p.rect_filled(rect, 8.0, Color32::from_rgb(36, 32, 28));
        }
        let ctx = ui.ctx().clone();
        let font = FontId::proportional(22.0);
        let left = rect.left_center() + Vec2::new(16.0, 0.0);
        let right = rect.right_center() - Vec2::new(16.0, 0.0);
        let label_col = if focused { Color32::WHITE } else { TEXT };
        let mut numeric = false;
        match row {
            Row::Field(f) => {
                p.text(left, Align2::LEFT_CENTER, f.label, font.clone(), label_col);
                let editing_this = self.editing == Some(EditTarget::Field(f));
                if editing_this {
                    self.draw_text_edit(ui, rect);
                } else {
                    let (v, col, arrows) = self.value_text(f);
                    numeric = matches!(f.kind, Kind::Int { .. } | Kind::Float { .. });
                    let preset_driven = f.custom_only && col == DIM;
                    if let (Kind::Bool { .. }, false) = (f.kind, preset_driven) {
                        let on = self.settings.as_ref().unwrap().get_bool(f);
                        let t = ctx.animate_bool_with_time(egui::Id::unique((f.section, f.key, "sw")), on, 0.1);
                        draw_switch(&p, right, t);
                    } else {
                        let nudge = self.nudge_offset(f.section, f.key);
                        draw_value(&p, right, &v, col, arrows && focused, nudge);
                    }
                }
            }
            Row::Exclude(n) => {
                let ex = self.settings.as_ref().is_some_and(|s| s.get_list("uniques", "exclude").contains(n));
                p.text(left, Align2::LEFT_CENTER, n, font.clone(), if ex { DIM } else { label_col });
                let t = ctx.animate_bool_with_time(egui::Id::unique((n.as_str(), "ex")), !ex, 0.1);
                draw_switch(&p, right, t);
            }
            Row::UiScale => {
                p.text(left, Align2::LEFT_CENTER, "UI size", font.clone(), label_col);
                numeric = true;
                let nudge = self.nudge_offset("", "ui_scale");
                draw_value(&p, right, &format!("{}%", self.ui_scale), TEXT, focused, nudge);
            }
            Row::ProfileName => {
                p.text(left, Align2::LEFT_CENTER, "Profile name", font.clone(), label_col);
                if self.editing == Some(EditTarget::ProfileName) {
                    self.draw_text_edit(ui, rect);
                } else {
                    draw_value(&p, right, &self.profile_name, TEXT, false, 0.0);
                }
            }
            Row::Make { stone, have, max } => {
                let n = self.make_count(*stone, *max);
                let can = *max > 0;
                let col = if can { label_col } else { DIM };
                let mut x = left.x - 6.0;
                if let Some(t) = self.icon(&ctx, &stone.code()) {
                    draw_icon(&p, &t, egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 22.0), Vec2::splat(44.0)));
                    x += 54.0;
                }
                p.text(egui::pos2(x, left.y), Align2::LEFT_CENTER, stone.name(), font.clone(), col);
                p.text(egui::pos2(left.x + 235.0, left.y), Align2::LEFT_CENTER, format!("have {have}"), FontId::proportional(17.0), DIM);
                // The full cost, or, when there isn't enough, the recipe with have/needed.
                let parts: Vec<(Stone, String, Color32)> = match &self.stash {
                    Ok(st) if can => {
                        let Plan { uses, .. } = upgrade::plan(&st.stock, *stone, n);
                        uses.into_iter().map(|(s, k)| (s, format!("×{k}"), TEXT)).collect()
                    }
                    Ok(st) => recipe_parts(*stone)
                        .into_iter()
                        .map(|(s, k)| {
                            let h = st.stock.get(&s).copied().unwrap_or(0);
                            (s, format!("{h}/{k}"), if h >= k { GOOD } else { DIM })
                        })
                        .collect(),
                    Err(_) => Vec::new(),
                };
                let (mut x, end) = (left.x + 320.0, right.x - 230.0);
                let more = parts.len();
                for (i, (s, amount, c)) in parts.into_iter().enumerate() {
                    if x + 70.0 > end {
                        p.text(egui::pos2(x, left.y), Align2::LEFT_CENTER, format!("+{}", more - i), FontId::proportional(17.0), DIM);
                        break;
                    }
                    x = self.draw_stone(&p, x, left.y, s, &amount, c);
                }
                let asking = self.confirm.as_ref().is_some_and(|(a, _, t)| {
                    *a == Action::Make(*stone, n) && t.elapsed() < Duration::from_secs(5)
                });
                if asking {
                    p.text(right, Align2::RIGHT_CENTER, "Press A again to make it", FontId::proportional(17.0), WARN);
                } else if can {
                    numeric = *max > 1;
                    draw_value(&p, right, &format!("make {n} of {max}"), ACCENT, focused && numeric, 0.0);
                }
            }
            Row::Downgrade { from, to, have } => {
                let full = self.stack_full(*to);
                let mut x = left.x - 6.0;
                if let Some(t) = self.icon(&ctx, &from.code()) {
                    draw_icon(&p, &t, egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 22.0), Vec2::splat(44.0)));
                    x += 54.0;
                }
                p.text(egui::pos2(x, left.y), Align2::LEFT_CENTER, from.name(), font.clone(), if full { DIM } else { label_col });
                p.text(egui::pos2(left.x + 235.0, left.y), Align2::LEFT_CENTER, format!("have {have}"), FontId::proportional(17.0), DIM);
                triangle(&p, egui::pos2(left.x + 330.0, left.y), 6.0, true, DIM);
                self.draw_stone(&p, left.x + 350.0, left.y, *to, "×1", if full { DIM } else { TEXT });
                let asking = self.confirm.as_ref().is_some_and(|(a, _, t)| {
                    *a == Action::Downgrade(*from) && t.elapsed() < Duration::from_secs(5)
                });
                if full {
                    p.text(right, Align2::RIGHT_CENTER, format!("{} stack is full", to.name()), FontId::proportional(17.0), DIM);
                } else if asking {
                    p.text(right, Align2::RIGHT_CENTER, "Press A again to downgrade", FontId::proportional(17.0), WARN);
                } else {
                    draw_value(&p, right, &format!("to {}", to.name()), ACCENT, false, 0.0);
                }
            }
            Row::Action { label, action, .. } => {
                let col = match action {
                    Action::SaveBuild => ACCENT,
                    Action::Quit => BAD,
                    _ => label_col,
                };
                triangle(&p, left + Vec2::new(5.0, 0.0), 6.0, true, col);
                p.text(left + Vec2::new(22.0, 0.0), Align2::LEFT_CENTER, label, font.clone(), col);
                if let Some((ca, prompt, t)) = &self.confirm {
                    if ca == action && t.elapsed() < Duration::from_secs(5) {
                        p.text(right, Align2::RIGHT_CENTER, prompt, FontId::proportional(17.0), WARN);
                    }
                }
            }
            _ => {}
        }
        (rect, self.click_of(rect, &resp, numeric))
    }

    fn click_of(&self, rect: egui::Rect, resp: &egui::Response, numeric: bool) -> Option<Click> {
        if !resp.clicked() || self.editing.is_some() {
            return None;
        }
        let x = resp.interact_pointer_pos().map(|p| p.x).unwrap_or(rect.left());
        Some(if !numeric || x <= rect.right() - VALUE_W {
            Click::Accept
        } else if x > rect.right() - VALUE_W / 2.0 {
            Click::Right
        } else {
            Click::Left
        })
    }

    fn draw_text_edit(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let edit_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + rect.width() * 0.32, rect.top() + 6.0),
            egui::pos2(rect.right() - 10.0, rect.bottom() - 6.0),
        );
        let resp = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut self.edit_buf).font(FontId::proportional(20.0)).desired_width(edit_rect.width()),
        );
        if self.edit_started {
            resp.request_focus();
            self.edit_started = false;
        }
    }
}

/// Base size: the system's scale, except on the Deck, where Game Mode reports a
/// scale from the small panel's DPI (~2x). There the UI is fitted to the screen's
/// pixels instead: 1280x800 is 100%, a 1080p TV ~135%.
impl TunerApp {
    fn apply_scale(&self, ctx: &egui::Context) {
        let (native, phys) = ctx.input(|i| {
            let native = i.viewport().native_pixels_per_point.unwrap_or(1.0);
            let r = i.viewport_rect();
            (native, r.size() * i.pixels_per_point())
        });
        let base = if self.deck {
            (phys.x / 1280.0).min(phys.y / 800.0).clamp(0.75, 3.0)
        } else {
            native
        };
        let zoom = base * self.ui_scale as f32 / 100.0 / native;
        if (ctx.zoom_factor() - zoom).abs() > 0.005 {
            // one line per change on stderr, to diagnose sizing reports from other machines
            eprintln!(
                "ui scale: native_ppp={native:.3} window_px={:.0}x{:.0} deck={} ui_scale={} base={base:.3} zoom {:.3} -> {zoom:.3}",
                phys.x,
                phys.y,
                self.deck,
                self.ui_scale,
                ctx.zoom_factor()
            );
            ctx.set_zoom_factor(zoom);
            // the new zoom only shows on the next frame, and an idle window doesn't repaint
            // by itself: without this the first (zoom 1.0) frame stays on screen
            ctx.request_repaint();
        }
    }
}

const UI_FILE: &str = ".tuner-ui";

fn load_ui_scale(root: &Path) -> i64 {
    ui_get(root, "ui_scale").and_then(|v| v.parse().ok()).unwrap_or(100i64).clamp(60, 250)
}

fn save_ui_scale(root: &Path, v: i64) {
    ui_set(root, "ui_scale", &v.to_string());
}

/// The app's own small settings: key=value lines next to settings.toml.
fn ui_get(root: &Path, key: &str) -> Option<String> {
    let t = std::fs::read_to_string(root.join(UI_FILE)).ok()?;
    t.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=').map(|v| v.trim().to_string()))
}

fn ui_set(root: &Path, key: &str, value: &str) {
    let old = std::fs::read_to_string(root.join(UI_FILE)).unwrap_or_default();
    let mut t: String = old.lines().filter(|l| l.split('=').next() != Some(key) && !l.trim().is_empty()).map(|l| format!("{l}\n")).collect();
    t.push_str(&format!("{key}={value}\n"));
    let _ = std::fs::write(root.join(UI_FILE), t);
}

fn load_stash(savepath: &str, hardcore: bool) -> Result<Stash, String> {
    let file = upgrade::find_stash(savepath, hardcore).ok_or_else(|| {
        let mode = if hardcore { "hardcore" } else { "softcore" };
        format!("No {mode} shared stash found for the save folder \"{savepath}\" (Setup tab). Play once with a character there first.")
    })?;
    let mtime = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let bytes = std::fs::read(&file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
    let stock = upgrade::read_stock(&bytes)?;
    let counts = upgrade::read_counts(&bytes)?;
    let (runes, gems) = Stone::targets();
    let with_max = |v: Vec<Stone>| v.into_iter().map(|s| (s, upgrade::max_makeable(&stock, s))).collect();
    let (runes, gems) = (with_max(runes), with_max(gems));
    let other = upgrade::find_stash(savepath, !hardcore).is_some();
    Ok(Stash { file, mtime, bytes, stock, counts, runes, gems, other })
}

/// One cube step: what goes in.
fn recipe_parts(stone: Stone) -> Vec<(Stone, u32)> {
    stone.recipe().map(|(lower, k, gem)| [(lower, k)].into_iter().chain(gem.map(|g| (g, 1))).collect()).unwrap_or_default()
}

fn draw_icon(p: &egui::Painter, t: &egui::TextureHandle, r: egui::Rect) {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    p.image(t.id(), r, uv, Color32::WHITE);
}

fn on_off(b: bool) -> &'static str {
    if b { "ON" } else { "off" }
}

fn fmt_float(x: f64, f: &Field) -> String {
    let d = match f.kind {
        Kind::Float { decimals, .. } => decimals as usize,
        _ => 2,
    };
    format!("{x:.d$}")
}

/// On/off switch; `t` is 0 (off) .. 1 (on), animated.
fn draw_switch(p: &egui::Painter, right: egui::Pos2, t: f32) {
    let track = egui::Rect::from_min_size(right - Vec2::new(56.0, 14.0), Vec2::new(56.0, 28.0));
    let off = Color32::from_rgb(60, 56, 50);
    let on = Color32::from_rgb(70, 150, 75);
    p.rect_filled(track, 14.0, lerp_color(off, on, t));
    let x = egui::lerp(track.left() + 14.0..=track.right() - 14.0, t);
    p.circle_filled(egui::pos2(x, track.center().y), 10.5, lerp_color(Color32::from_gray(170), Color32::WHITE, t));
}

fn triangle(p: &egui::Painter, c: egui::Pos2, r: f32, right: bool, col: Color32) {
    let d = if right { 1.0 } else { -1.0 };
    let pts = vec![
        c + Vec2::new(d * r, 0.0),
        c + Vec2::new(-d * r * 0.7, -r),
        c + Vec2::new(-d * r * 0.7, r),
    ];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// `nudge`: short horizontal kick (px) after the value changed.
fn draw_value(p: &egui::Painter, right: egui::Pos2, v: &str, col: Color32, arrows: bool, nudge: f32) {
    let font = FontId::proportional(22.0);
    let galley = p.layout_no_wrap(v.to_string(), font.clone(), col);
    let w = galley.size().x;
    if arrows {
        let kick = Vec2::new(nudge, 0.0);
        let (lc, rc) = if nudge < 0.0 { (Color32::WHITE, ACCENT) } else if nudge > 0.0 { (ACCENT, Color32::WHITE) } else { (ACCENT, ACCENT) };
        triangle(p, right - Vec2::new(7.0, 0.0) + if nudge > 0.0 { kick } else { Vec2::ZERO }, 7.0, true, rc);
        let vr = right - Vec2::new(30.0, 0.0);
        p.text(vr + kick * 0.5, Align2::RIGHT_CENTER, v, font, col);
        triangle(p, vr - Vec2::new(w + 17.0, 0.0) + if nudge < 0.0 { kick } else { Vec2::ZERO }, 7.0, false, lc);
    } else {
        // long text (paths): keep it inside the value area
        let max = 700.0;
        if w > max {
            let chars: Vec<char> = v.chars().collect();
            let keep = ((chars.len() as f32) * max / w) as usize;
            let tail: String = chars[chars.len().saturating_sub(keep)..].iter().collect();
            p.text(right, Align2::RIGHT_CENTER, format!("…{tail}"), font, col);
        } else {
            p.text(right, Align2::RIGHT_CENTER, v, font, col);
        }
    }
}

fn keycap(ui: &mut egui::Ui, key: &str, label: &str) {
    egui::Frame::new()
        .fill(Color32::from_rgb(55, 50, 44))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(key).size(15.0).strong().color(Color32::WHITE));
        });
    ui.label(RichText::new(label).size(15.0).color(DIM));
    ui.add_space(10.0);
}

fn setup_style(ctx: &egui::Context) {
    use egui::TextStyle::*;
    ctx.set_visuals(egui::Visuals::dark());
    // UI size is managed by the app (Setup → UI size), so egui's own Ctrl+/- zoom stays off.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (Heading, FontId::proportional(28.0)),
            (Body, FontId::proportional(20.0)),
            (Button, FontId::proportional(20.0)),
            (Small, FontId::proportional(15.0)),
            (Monospace, FontId::monospace(15.0)),
        ]
        .into();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.override_text_color = Some(TEXT);
        style.spacing.item_spacing = Vec2::new(8.0, 4.0);
        style.spacing.scroll.bar_width = 10.0;
    });
}

impl eframe::App for TunerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(if ctx.input(|i| i.focused) { 16 } else { 250 }));
        self.apply_scale(&ctx);

        // Closing with unsaved changes asks first.
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.settings.as_ref().is_some_and(|s| s.dirty())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.goto_tab(Tab::Build);
            self.confirm = Some((Action::Quit, "Unsaved changes. Press A again to quit without saving.".into(), Instant::now()));
            self.focus[self.tab] = 6;
        }

        // Finished version check -> banner on Overview.
        if self.pending_version_check {
            if let State::Done { what, .. } = self.runner.state() {
                if what == "Version check" {
                    self.pending_version_check = false;
                    self.version_lines = self
                        .runner
                        .lines()
                        .into_iter()
                        .filter_map(|l| {
                            l.strip_prefix("OK   ")
                                .map(|r| (true, r.to_string()))
                                .or_else(|| l.strip_prefix("OLD  ").map(|r| (false, r.to_string())))
                        })
                        .collect();
                }
            }
        }

        // Keep egui's own keyboard focus off our rows (it would double-fire Space/Enter).
        if self.editing.is_none() {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }

        let acts = self.input.poll(&ctx, self.editing.is_some());
        let mut rows = self.rows();
        let focusables: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.focusable()).map(|(i, _)| i).collect();
        let nf = focusables.len().max(1);
        self.focus[self.tab] = self.focus[self.tab].min(nf - 1);

        for a in acts {
            if self.editing.is_some() {
                match a {
                    Act::Accept => self.commit_edit(),
                    Act::Back => self.editing = None,
                    _ => {}
                }
                continue;
            }
            let fi = self.focus[self.tab];
            if self.bar_focus {
                match a {
                    Act::Left | Act::BigLeft | Act::PrevTab => {
                        self.tab = (self.tab + TABS.len() - 1) % TABS.len();
                        self.scroll_to_focus = true;
                    }
                    Act::Right | Act::BigRight | Act::NextTab => {
                        self.tab = (self.tab + 1) % TABS.len();
                        self.scroll_to_focus = true;
                    }
                    Act::Down | Act::Accept | Act::Back => {
                        self.bar_focus = false;
                        self.scroll_to_focus = true;
                    }
                    Act::Build => self.do_action(Action::SaveBuild, &ctx),
                    Act::Fullscreen => self.do_action(Action::ToggleFullscreen, &ctx),
                    _ => {}
                }
                rows = self.rows();
                continue;
            }
            match a {
                Act::Up if fi == 0 => {
                    self.bar_focus = true;
                }
                Act::Up => {
                    self.focus[self.tab] = if fi == 0 { nf - 1 } else { fi - 1 };
                    self.scroll_to_focus = true;
                }
                Act::Down => {
                    self.focus[self.tab] = (fi + 1) % nf;
                    self.scroll_to_focus = true;
                }
                Act::PrevTab => {
                    self.tab = (self.tab + TABS.len() - 1) % TABS.len();
                    self.scroll_to_focus = true;
                }
                Act::NextTab => {
                    self.tab = (self.tab + 1) % TABS.len();
                    self.scroll_to_focus = true;
                }
                Act::Back => {
                    if !self.craft_back() && self.tab != 0 {
                        self.tab = 0;
                        self.scroll_to_focus = true;
                    }
                }
                Act::Build => {
                    if self.settings.is_some() {
                        self.do_action(Action::SaveBuild, &ctx);
                    }
                }
                Act::Fullscreen => self.do_action(Action::ToggleFullscreen, &ctx),
                other => {
                    if let Some(&ri) = focusables.get(fi) {
                        let row = rows[ri].clone();
                        self.row_input(&row, other, &ctx);
                    }
                }
            }
            // rows can change after an action (e.g. Detect adds rows)
            rows = self.rows();
        }

        // ---------------------------------------------------------- top bar
        egui::Panel::top("tabs")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(14, 10)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Fit every tab, LT/RT and the "unsaved" badge into the logical width we have
                    // (it depends on window size and zoom): show the title only when there is room,
                    // and shrink the tab font when even the tabs alone don't fit.
                    let avail = ui.available_width();
                    let tabs_w = |ui: &egui::Ui, size: f32| -> f32 {
                        let pad = 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
                        TABS.iter()
                            .map(|(_, n)| {
                                egui::WidgetText::from(RichText::new(*n).size(size))
                                    .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button)
                                    .size()
                                    .x
                                    + pad
                            })
                            .sum()
                    };
                    const RESERVE: f32 = 240.0; // LT + RT keycaps and the saved/unsaved badge
                    let full = tabs_w(ui, 19.0);
                    let tab_size = if full + RESERVE <= avail { 19.0 } else { (19.0 * (avail - RESERVE) / full).clamp(11.0, 19.0) };
                    if full + RESERVE + 230.0 <= avail {
                        ui.label(RichText::new("SPTuned Tuner").size(24.0).strong().color(ACCENT));
                        ui.add_space(16.0);
                    }
                    keycap(ui, if self.input.last_was_pad { "LT" } else { "Q" }, "");
                    let pill = ui.painter().add(egui::Shape::Noop);
                    let mut sel_rect = None;
                    for (i, (_, name)) in TABS.iter().enumerate() {
                        let sel = i == self.tab;
                        let txt = RichText::new(*name).size(tab_size).color(if sel { Color32::BLACK } else { TEXT });
                        let b = egui::Button::new(txt)
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .corner_radius(6.0)
                            .min_size(Vec2::new(0.0, 34.0));
                        let resp = ui.add(b);
                        if sel {
                            sel_rect = Some(resp.rect);
                        }
                        if resp.clicked() {
                            self.tab = i;
                            self.scroll_to_focus = true;
                        }
                    }
                    if let Some(r) = sel_rect {
                        let l = ctx.animate_value_with_time(egui::Id::unique("tab_l"), r.left(), 0.1);
                        let rt = ctx.animate_value_with_time(egui::Id::unique("tab_r"), r.right(), 0.1);
                        let rr = egui::Rect::from_x_y_ranges(l..=rt, r.y_range());
                        // tab bar has D-pad focus: white ring, fades in/out quickly
                        let ring = ctx.animate_bool_with_time(egui::Id::unique("bar_focus"), self.bar_focus, 0.1);
                        let mut shapes = vec![egui::Shape::rect_filled(rr, 6.0, ACCENT)];
                        if ring > 0.0 {
                            shapes.push(egui::Shape::rect_stroke(
                                rr.expand(3.0),
                                8.0,
                                Stroke::new(2.0, Color32::WHITE.gamma_multiply(ring)),
                                egui::StrokeKind::Outside,
                            ));
                        }
                        ui.painter().set(pill, egui::Shape::Vec(shapes));
                    }
                    keycap(ui, if self.input.last_was_pad { "RT" } else { "E" }, "");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.settings.as_ref().is_some_and(|s| s.dirty()) {
                            ui.label(RichText::new("unsaved").color(WARN).size(18.0));
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 5.0, WARN);
                        } else if self.settings.is_some() {
                            ui.label(RichText::new("saved").color(DIM).size(18.0));
                        }
                    });
                });
            });

        // ------------------------------------------------------- bottom bar
        let focus_row = focusables.get(self.focus[self.tab]).and_then(|&i| rows.get(i)).cloned();
        let help = if self.bar_focus {
            "Tabs: left/right switches tab, Down or A goes back to the list. LT/RT switch tabs from anywhere.".to_string()
        } else {
            focus_row.as_ref().map(|r| self.help_for(r)).unwrap_or_default()
        };
        egui::Panel::bottom("hints")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(14, 8)))
            .show(ui, |ui| {
                ui.set_min_height(100.0);
                ui.label(RichText::new(help).size(18.0).color(TEXT));
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.set_min_height(24.0);
                    if let Some((msg, col, t)) = &self.toast {
                        let e = t.elapsed().as_secs_f32();
                        if e < 5.0 {
                            // quick fade in, fade out over the last 0.4 s
                            let a = (e / 0.12).min(1.0) * ((5.0 - e) / 0.4).min(1.0);
                            ui.label(RichText::new(msg).size(17.0).color(col.gamma_multiply(a)));
                            ui.add_space(16.0);
                        }
                    }
                    match self.runner.state() {
                        State::Running(w) => {
                            ui.spinner();
                            ui.label(RichText::new(format!("{w}…")).size(17.0).color(WARN));
                        }
                        State::Done { what, code } if what != "Version check" => {
                            let ok = code == Some(0);
                            ui.label(
                                RichText::new(if ok { format!("{what} OK") } else { format!("{what} failed ({})", code.unwrap_or(-1)) })
                                    .size(17.0)
                                    .color(if ok { GOOD } else { BAD }),
                            );
                        }
                        _ => {}
                    }
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pad = self.input.last_was_pad;
                        // right_to_left: last hint first
                        if !pad {
                            keycap(ui, "F11", "fullscreen");
                        }
                        keycap(ui, if pad { "Start" } else { "F5" }, "save & build");
                        let craft = self.tab() == Tab::Craft;
                        keycap(ui, if pad { "B" } else { "Esc" }, if craft && self.craft.is_deep() { "back to the list" } else { "overview" });
                        if craft && self.craft.can_fav() {
                            keycap(ui, "X", "favourite");
                        }
                        keycap(ui, if pad { "Y" } else { "R" }, "default");
                        if pad {
                            keycap(ui, "LT/RT", "tabs");
                        } else {
                            keycap(ui, "Shift+Arrows", "big step");
                        }
                        keycap(ui, if pad { "D-pad" } else { "Arrows" }, "change");
                        keycap(ui, if pad { "A" } else { "Enter" }, "select");
                    });
                });
            });

        // ---------------------------------------------------------- content
        egui::CentralPanel::default_margins()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(18, 12)))
            .show(ui, |ui| {
                let focused_ri = if self.bar_focus { None } else { focusables.get(self.focus[self.tab]).copied() };
                let mut clicked: Option<(usize, Click)> = None;
                let is_build = self.tab() == Tab::Build;
                let list_h = if is_build { (ui.available_height() * 0.5).max(200.0) } else { ui.available_height() };
                egui::ScrollArea::vertical()
                    .id_salt(("rows", self.tab))
                    .max_height(list_h)
                    .auto_shrink([false, !is_build])
                    .show(ui, |ui| {
                        let hl = ui.painter().add(egui::Shape::Noop);
                        let origin = ui.min_rect().top();
                        let mut focus_rect = None;
                        for (ri, row) in rows.iter().enumerate() {
                            let focused = Some(ri) == focused_ri;
                            let (rect, click) = self.draw_row(ui, row, focused);
                            if focused {
                                focus_rect = Some(rect);
                                if self.scroll_to_focus {
                                    ui.scroll_to_rect(rect.expand(30.0), None);
                                }
                            }
                            if let Some(c) = click {
                                clicked = Some((ri, c));
                            }
                        }
                        // Highlight slides to the focused row (in content coordinates, so scrolling doesn't lag it).
                        if let Some(r) = focus_rect {
                            let id = egui::Id::unique(("focus_hl", self.tab));
                            let top = ctx.animate_value_with_time(id.with("t"), r.top() - origin, 0.08) + origin;
                            let bot = ctx.animate_value_with_time(id.with("b"), r.bottom() - origin, 0.08) + origin;
                            let rr = egui::Rect::from_x_y_ranges(r.x_range(), top..=bot);
                            ui.painter().set(
                                hl,
                                egui::Shape::Vec(vec![
                                    egui::Shape::rect_filled(rr, 8.0, ACCENT_BG),
                                    egui::Shape::rect_stroke(rr.shrink(1.0), 8.0, Stroke::new(2.0, ACCENT), egui::StrokeKind::Inside),
                                ]),
                            );
                        }
                    });
                self.scroll_to_focus = false;

                if is_build {
                    ui.add_space(8.0);
                    ui.separator();
                    let lines = self.runner.lines();
                    egui::Frame::new().fill(Color32::from_rgb(10, 9, 8)).corner_radius(6.0).inner_margin(10).show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("log")
                            .stick_to_bottom(true)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if lines.is_empty() {
                                    ui.label(RichText::new("Build output shows up here.").monospace().color(DIM));
                                }
                                for l in lines {
                                    let col = if l.contains("WARNING") || l.contains("!!!") || l.starts_with("OLD") {
                                        WARN
                                    } else if l.starts_with("ERROR") || l.contains("Error") || l.starts_with("can't") {
                                        BAD
                                    } else if l.starts_with("mod written") || l.starts_with("OK") {
                                        GOOD
                                    } else {
                                        TEXT
                                    };
                                    ui.label(RichText::new(l).monospace().size(15.0).color(col));
                                }
                            });
                    });
                }

                if let Some((ri, c)) = clicked {
                    self.bar_focus = false;
                    if let Some(fi) = focusables.iter().position(|&x| x == ri) {
                        self.focus[self.tab] = fi;
                    }
                    let row = rows[ri].clone();
                    let a = match c {
                        Click::Accept => Act::Accept,
                        Click::Left => Act::Left,
                        Click::Right => Act::Right,
                    };
                    self.row_input(&row, a, &ctx);
                }
            });
    }
}
