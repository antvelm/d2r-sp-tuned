//! The Crafting tab: list of cube recipes, one recipe in detail, and the stat picker.

use super::*;
use crate::craft::{self, Book, Family, Recipe, Section, Sources, Tier, When};
use std::collections::HashSet;

const MAGIC: Color32 = Color32::from_rgb(120, 140, 255);
const RARE: Color32 = Color32::from_rgb(240, 225, 100);
const SET: Color32 = Color32::from_rgb(90, 210, 90);
const LOCKED: Color32 = Color32::from_rgb(110, 108, 104);

#[derive(Clone, PartialEq)]
pub(super) enum CRow {
    Find,
    ReadyOnly,
    Recipe(usize),
    Stat(Option<String>),
    /// Title of an open recipe; A goes back to the list.
    Title(usize),
    Cards(usize),
    Line { text: String, grey: String, col: Color32 },
    CharLevel,
    ItemLevel,
    /// Many bases: left/right goes through them.
    BasePick,
    Base(String),
    Fam(usize),
    Tier(usize, usize),
}

impl CRow {
    pub(super) fn focusable(&self) -> bool {
        !matches!(self, CRow::Cards(_) | CRow::Line { .. })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    List,
    Recipe(usize),
    Stats,
}

/// How a craft can have the stat that is searched for.
struct Hit {
    fixed: bool,
    /// Best size at the chosen levels and its chance, or the craft level it needs.
    roll: Option<Result<(String, f64), i64>>,
}

type Stamp = Vec<(PathBuf, Option<SystemTime>)>;

pub(super) struct CraftUi {
    book: Option<Result<Book, String>>,
    seen: Option<(Instant, Sources, Stamp)>,
    view: View,
    char_lvl: i64,
    item_lvl: i64,
    stat: Option<String>,
    ready_only: bool,
    favs: Vec<String>,
    /// Base picked per recipe.
    base: HashMap<usize, String>,
    open: HashSet<String>,
    fams: Option<((String, i64), Vec<Family>)>,
    hits: Option<((String, i64, i64), HashMap<usize, Hit>)>,
}

impl CraftUi {
    pub(super) fn new(root: &Path) -> Self {
        let lvl = |k: &str, d: i64| ui_get(root, k).and_then(|v| v.parse().ok()).unwrap_or(d).clamp(1, craft::MAX_LEVEL);
        Self {
            book: None,
            seen: None,
            view: View::List,
            char_lvl: lvl("craft_char_level", 90),
            item_lvl: lvl("craft_item_level", 85),
            stat: None,
            ready_only: false,
            favs: ui_get(root, "craft_favourites").map(|v| v.split('|').filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default(),
            base: HashMap::new(),
            open: HashSet::new(),
            fams: None,
            hits: None,
        }
    }

    /// A recipe or the stat list is open, so B goes back to the list.
    pub(super) fn is_deep(&self) -> bool {
        self.view != View::List
    }

    pub(super) fn can_fav(&self) -> bool {
        self.view != View::Stats
    }

    pub(super) fn icon_files(&self, code: &str) -> Vec<String> {
        self.book().map(|b| b.icon_files(code)).unwrap_or_default()
    }

    fn book(&self) -> Option<&Book> {
        self.book.as_ref()?.as_ref().ok()
    }

    /// The base the numbers are for: the picked one, else the one with the best random
    /// stats (weapons other than the caster's: the most damage).
    fn base_code(&self, b: &Book, i: usize) -> Option<String> {
        let r = &b.recipes[i];
        if let Some(c) = self.base.get(&i).filter(|c| r.bases().contains(c)) {
            return Some(c.clone());
        }
        let lvl = r.level(self.char_lvl, self.item_lvl);
        let by_damage = r.bases().len() > 3 && r.section != Section::Caster;
        r.bases()
            .iter()
            .filter_map(|c| b.base(c))
            .max_by_key(|x| {
                let dmg = x.damage.map_or(0, |d| d.0 + d.1);
                if by_damage { (dmg, 0) } else { (craft::affix_level(lvl, x), x.defense.1) }
            })
            .map(|x| x.code.clone())
    }

    fn refresh_fams(&mut self, i: usize) {
        let Some(Ok(b)) = &self.book else { return };
        let Some(code) = self.base_code(b, i) else { return };
        let lvl = b.recipes[i].level(self.char_lvl, self.item_lvl);
        let key = (code, lvl);
        if self.fams.as_ref().is_none_or(|f| f.0 != key) {
            let v = b.base(&key.0).map(|x| b.families(x, lvl)).unwrap_or_default();
            self.fams = Some((key, v));
        }
    }

    fn refresh_hits(&mut self) {
        let Some(stat) = self.stat.clone() else { return };
        let key = (stat, self.char_lvl, self.item_lvl);
        if self.hits.as_ref().is_some_and(|h| h.0 == key) {
            return;
        }
        let Some(Ok(b)) = &self.book else { return };
        let mut out = HashMap::new();
        // crafts for the same slot often share the base
        let mut done: HashMap<(String, i64), Vec<Family>> = HashMap::new();
        for (i, r) in b.recipes.iter().enumerate().filter(|(_, r)| r.crafted) {
            let fixed = b.has_fixed(r, &key.0);
            let mut roll = None;
            if b.can_roll(r, &key.0) {
                let code = self.base_code(b, i).unwrap_or_default();
                let lvl = r.level(self.char_lvl, self.item_lvl);
                let fams = done.entry((code.clone(), lvl)).or_insert_with(|| b.base(&code).map(|x| b.families(x, lvl)).unwrap_or_default());
                let mine: Vec<&Family> = fams.iter().filter(|f| f.label.split(" + ").any(|l| l == key.0)).collect();
                let best = mine.iter().filter_map(|f| f.best().map(|t| (t.level, best_text(f, t)))).max_by_key(|x| x.0);
                roll = match best {
                    Some((_, text)) => Some(Ok((text, mine.iter().map(|f| f.chance).sum()))),
                    None => mine.iter().filter_map(|f| f.next().map(|n| n.1)).min().map(Err),
                };
            }
            if fixed || roll.is_some() {
                out.insert(i, Hit { fixed, roll });
            }
        }
        self.hits = Some((key, out));
    }
}

/// "+1 to 2 to one skill tree" instead of the text of one of 24 trees.
fn best_text(f: &Family, t: &Tier) -> String {
    if !f.kinds {
        return t.text.clone();
    }
    let n = f.tiers.iter().filter(|x| x.when == When::Now).count();
    if n == 1 { t.text.clone() } else { format!("{n} possible, A shows them") }
}

fn percent(c: f64) -> String {
    match c * 100.0 {
        0.0 => "0%".into(),
        x if x < 1.0 => "<1%".into(),
        x => format!("{x:.0}%"),
    }
}

fn label_color(label: &str) -> Color32 {
    match label.split(' ').next().unwrap_or("") {
        "Magic" => MAGIC,
        "Rare" => RARE,
        "Unique" | "Latent" | "Stone" => ACCENT,
        "Set" => SET,
        _ => TEXT,
    }
}

/// One line of text, cut off with … at `max` width. Returns the right edge.
fn fit(p: &egui::Painter, left: egui::Pos2, max: f32, text: &str, size: f32, col: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(size), col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max.max(10.0));
    let g = p.layout_job(job);
    let w = g.size().x;
    p.galley(left - Vec2::new(0.0, g.size().y / 2.0), g, col);
    left.x + w
}

/// Drawn, because the font has no star.
fn star(p: &egui::Painter, c: egui::Pos2, r: f32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, WARN);
    for i in 0..10u32 {
        let a = i as f32 * std::f32::consts::PI / 5.0;
        let d = if i % 2 == 0 { r } else { r * 0.45 };
        m.colored_vertex(c + Vec2::new(a.sin() * d, -a.cos() * d), WARN);
        m.add_triangle(0, i + 1, (i + 1) % 10 + 1);
    }
    p.add(m);
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

impl TunerApp {
    // ---------------------------------------------------------------- data
    /// Reads the recipe book when the tab opens, and again after a build.
    fn refresh_book(&mut self) {
        let Some(s) = &self.settings else { return };
        if self.craft.seen.as_ref().is_some_and(|(t, ..)| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        let vanilla = self.root.join(s.get_str(schema::field("", "vanilla_excel")));
        let built = crate::build::mod_dir(&self.root.join("settings.toml")).and_then(|d| {
            let mpq = format!("{}.mpq", d.file_name()?.to_str()?);
            Some(d.join(mpq).join("data/global/excel")).filter(|p| p.is_dir())
        });
        let src = Sources { vanilla, built };
        let stamp = src.stamp();
        if self.craft.seen.as_ref().is_none_or(|(_, a, b)| *a != src || *b != stamp) && !self.runner.busy() {
            let c = &mut self.craft;
            c.book = Some(Book::load(&src, &self.root.join("reference/data/hd/items/items.json")));
            c.fams = None;
            c.hits = None;
            let n = c.book().map_or(0, |b| b.recipes.len());
            if matches!(c.view, View::Recipe(i) if i >= n) {
                c.view = View::List;
            }
            self.icons.clear(); // items.json may be new too
        }
        self.craft.seen = Some((Instant::now(), src, stamp));
    }

    fn counts(&self) -> Option<&BTreeMap<String, u32>> {
        self.stash.as_ref().ok().map(|s| &s.counts)
    }

    /// Icon of any item code, with its size.
    fn draw_item(&mut self, p: &egui::Painter, area: egui::Rect, code: Option<&str>, dim: bool) {
        let Some(t) = code.and_then(|c| self.icon(p.ctx(), c)) else {
            p.rect_stroke(area.shrink(4.0), 6.0, Stroke::new(1.0, Color32::from_rgb(70, 64, 56)), egui::StrokeKind::Inside);
            p.text(area.center(), Align2::CENTER_CENTER, "?", FontId::proportional(area.height() * 0.45), DIM);
            return;
        };
        let s = t.size_vec2();
        let r = egui::Rect::from_center_size(area.center(), s * (area.width() / s.x).min(area.height() / s.y));
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.image(t.id(), r, uv, if dim { Color32::from_white_alpha(90) } else { Color32::WHITE });
    }

    // ---------------------------------------------------------------- rows
    pub(super) fn craft_rows(&mut self, r: &mut Vec<Row>) {
        self.refresh_book();
        self.refresh_stash();
        match &self.craft.book {
            None => return,
            Some(Err(e)) => {
                r.push(Row::Info(format!("Can't read the game tables: {e}"), BAD));
                r.push(Row::Info("Extract the vanilla tables with tools/casc_extract.py (see the main README).".into(), DIM));
                return;
            }
            Some(Ok(_)) => {}
        }
        match self.craft.view {
            View::List => self.list_rows(r),
            View::Recipe(i) => self.recipe_rows(r, i),
            View::Stats => {
                r.push(Row::Info("Pick a stat to see which crafts can have it.".into(), DIM));
                r.push(Row::Craft(CRow::Stat(None)));
                let all = self.craft.book().map(Book::all_stats).unwrap_or_default();
                r.extend(all.into_iter().map(|s| Row::Craft(CRow::Stat(Some(s)))));
            }
        }
    }

    fn list_rows(&mut self, r: &mut Vec<Row>) {
        self.craft.refresh_hits();
        let c = &self.craft;
        let Some(b) = c.book() else { return };
        r.push(Row::Craft(CRow::Find));
        r.push(Row::Craft(CRow::ReadyOnly));
        if c.ready_only && self.counts().is_none() {
            r.push(Row::Info("Can't read your shared stash, so the tuner doesn't know what you have (see the Upgrade tab).".into(), WARN));
        }
        let show = |i: usize| {
            let rec = &b.recipes[i];
            (c.stat.is_none() || c.hits.as_ref().is_some_and(|h| h.1.contains_key(&i)))
                && (!c.ready_only || self.counts().is_some_and(|n| craft::can_make(rec, n)))
        };
        let is_fav = |i: usize| c.favs.contains(&b.recipes[i].name);
        let before = r.len();
        let favs: Vec<usize> = (0..b.recipes.len()).filter(|&i| is_fav(i) && show(i)).collect();
        if !favs.is_empty() {
            r.push(Row::Header("Favourites".into()));
            r.extend(favs.into_iter().map(|i| Row::Craft(CRow::Recipe(i))));
        }
        let mut last = None;
        for i in (0..b.recipes.len()).filter(|&i| !is_fav(i) && show(i)) {
            let s = b.recipes[i].section;
            if last != Some(s) {
                r.push(Row::Header(s.title().into()));
                last = Some(s);
            }
            r.push(Row::Craft(CRow::Recipe(i)));
        }
        if r.len() == before {
            r.push(Row::Info("No recipe fits. Change the two rows above.".into(), DIM));
        }
        r.push(Row::Info(b.source.clone(), DIM));
    }

    fn recipe_rows(&mut self, out: &mut Vec<Row>, i: usize) {
        self.craft.refresh_fams(i);
        let c = &self.craft;
        let Some(b) = c.book() else { return };
        let r = &b.recipes[i];
        let line = |text: String, col| Row::Craft(CRow::Line { text, grey: String::new(), col });
        out.push(Row::Craft(CRow::Title(i)));
        out.push(Row::Craft(CRow::Cards(i)));
        if !r.fixed.is_empty() {
            out.push(Row::Header(if r.section == Section::Upgrade { "What changes" } else { "Always on it" }.into()));
            for l in &r.fixed {
                let grey = l.vanilla.as_ref().map(|v| format!("normal game: {v}")).unwrap_or_default();
                out.push(Row::Craft(CRow::Line { text: l.text.clone(), grey, col: MAGIC }));
            }
        }
        for n in &r.notes {
            out.push(line(n.clone(), TEXT));
        }
        let Some(rule) = r.level_rule() else { return };
        out.push(Row::Header("Item level".into()));
        let (by_char, by_item) = r.uses_levels();
        if by_char {
            out.push(Row::Craft(CRow::CharLevel));
        }
        if by_char && by_item {
            out.push(Row::Craft(CRow::ItemLevel));
        }
        let lvl = r.level(c.char_lvl, c.item_lvl);
        if !r.crafted {
            if by_char {
                out.push(line(format!("The new item has level {lvl}. {rule}"), TEXT));
            } else {
                out.push(line(rule, TEXT));
            }
            return;
        }
        let Some(base) = c.fams.as_ref().and_then(|f| b.base(&f.0.0)) else { return };
        let odds = craft::affix_odds(lvl);
        let odds_text = if odds[3] == 100 {
            "always 4 random stats".to_string()
        } else {
            let v: Vec<String> = odds.iter().enumerate().filter(|(_, p)| **p > 0).map(|(n, p)| format!("{} {p}%", n + 1)).collect();
            format!("number of random stats: {}", v.join(", "))
        };
        out.push(line(format!("Craft level {lvl}  ·  {odds_text}  ·  random stats up to level {}", craft::affix_level(lvl, base)), ACCENT));
        if let Some(next) = [31, 51, 71].into_iter().find(|n| *n > lvl) {
            let char_need = (c.char_lvl..=craft::MAX_LEVEL).find(|l| r.level(*l, c.item_lvl) >= next);
            let item_need = (c.item_lvl..=craft::MAX_LEVEL).find(|l| r.level(c.char_lvl, *l) >= next);
            let how: Vec<String> = [char_need.map(|l| format!("character level {l}")), item_need.map(|l| format!("a magic item of level {l}"))].into_iter().flatten().collect();
            let least = craft::affix_odds(next).iter().position(|p| *p > 0).unwrap_or(0) + 1;
            let how = if how.is_empty() { "raise both".into() } else { how.join(" or ") };
            out.push(line(format!("At least {least} random stats from craft level {next}: {how}."), DIM));
        }
        out.push(line("Level to wear it: the highest level a random stat asks for, +10, +3 for each random stat (98 at most).".into(), DIM));
        match r.bases().len() {
            0 | 1 => {}
            2 | 3 => {
                out.push(Row::Header("Base item: A picks one".into()));
                out.extend(r.bases().iter().map(|x| Row::Craft(CRow::Base(x.clone()))));
            }
            _ => {
                out.push(Row::Header("Base item".into()));
                out.push(Row::Craft(CRow::BasePick));
            }
        }
        let fams = c.fams.as_ref().map(|f| f.1.as_slice()).unwrap_or(&[]);
        for prefix in [true, false] {
            out.push(Row::Header(format!("Random {}, 3 at most: chance to be on the item", if prefix { "prefixes" } else { "suffixes" })));
            for (fi, f) in fams.iter().enumerate().filter(|(_, f)| f.prefix == prefix) {
                out.push(Row::Craft(CRow::Fam(fi)));
                if f.tiers.len() > 1 && c.open.contains(&fam_key(f)) {
                    out.extend((0..f.tiers.len()).map(|t| Row::Craft(CRow::Tier(fi, t))));
                }
            }
        }
        out.push(Row::Info(b.source.clone(), DIM));
    }

    // --------------------------------------------------------------- input
    fn craft_goto(&mut self, v: View) {
        let from = self.craft.view;
        self.craft.view = v;
        self.scroll_to_focus = true;
        // back in the list: on the row it was opened from
        let want = match (from, v) {
            (View::Recipe(i), View::List) => Some(CRow::Recipe(i)),
            (View::List, View::Stats) => Some(CRow::Stat(self.craft.stat.clone())),
            _ => None,
        };
        self.focus[self.tab] = want.and_then(|w| self.craft_find(&w)).unwrap_or(0);
    }

    /// Focus position of a row on the current view.
    fn craft_find(&mut self, want: &CRow) -> Option<usize> {
        self.rows().iter().filter(|r| r.focusable()).position(|r| matches!(r, Row::Craft(c) if c == want))
    }

    /// B on this tab; false when there is nothing to go back to.
    pub(super) fn craft_back(&mut self) -> bool {
        if self.tab() != Tab::Craft || self.craft.view == View::List {
            return false;
        }
        self.craft_goto(View::List);
        true
    }

    fn toggle_fav(&mut self, i: usize) {
        let Some(name) = self.craft.book().map(|b| b.recipes[i].name.clone()) else { return };
        let favs = &mut self.craft.favs;
        let was = favs.iter().position(|n| *n == name);
        match was {
            Some(k) => drop(favs.remove(k)),
            None => favs.push(name.clone()),
        }
        ui_set(&self.root, "craft_favourites", &self.craft.favs.join("|"));
        self.toast(if was.is_some() { format!("{name} is no longer a favourite") } else { format!("{name} is now at the top of the list") }, GOOD);
        if self.craft.view == View::List {
            // the row moved: stay on it
            if let Some(f) = self.craft_find(&CRow::Recipe(i)) {
                self.focus[self.tab] = f;
                self.scroll_to_focus = true;
            }
        }
    }

    fn cycle_stat(&mut self, dir: i64) {
        let all = self.craft.book().map(Book::all_stats).unwrap_or_default();
        let n = all.len() as i64 + 1; // 0 = any
        let cur = self.craft.stat.as_ref().and_then(|s| all.iter().position(|x| x == s)).map_or(0, |i| i as i64 + 1);
        let to = (cur + dir).rem_euclid(n);
        self.craft.stat = (to > 0).then(|| all[to as usize - 1].clone());
    }

    pub(super) fn craft_input(&mut self, row: &CRow, a: Act) {
        let dir: i64 = match a {
            Act::Left => -1,
            Act::Right => 1,
            Act::BigLeft => -5,
            Act::BigRight => 5,
            _ => 0,
        };
        let open = match self.craft.view {
            View::Recipe(i) => Some(i),
            _ => None,
        };
        if a == Act::Delete {
            match (row, open) {
                (CRow::Recipe(i), _) => self.toggle_fav(*i),
                (_, Some(i)) => self.toggle_fav(i),
                _ => {}
            }
            return;
        }
        match row {
            CRow::Find => match a {
                Act::Accept => self.craft_goto(View::Stats),
                Act::Reset => self.craft.stat = None,
                _ if dir != 0 => self.cycle_stat(dir.signum()),
                _ => {}
            },
            CRow::ReadyOnly => match a {
                Act::Accept => self.craft.ready_only = !self.craft.ready_only,
                Act::Reset => self.craft.ready_only = false,
                _ if dir != 0 => self.craft.ready_only = !self.craft.ready_only,
                _ => {}
            },
            CRow::Recipe(i) if a == Act::Accept => self.craft_goto(View::Recipe(*i)),
            CRow::Stat(s) if a == Act::Accept => {
                self.craft.stat = s.clone();
                self.craft_goto(View::List);
            }
            CRow::Title(_) if a == Act::Accept => self.craft_goto(View::List),
            CRow::CharLevel | CRow::ItemLevel => {
                let is_char = *row == CRow::CharLevel;
                let (v, default, key) = if is_char {
                    (&mut self.craft.char_lvl, 90, "craft_char_level")
                } else {
                    (&mut self.craft.item_lvl, 85, "craft_item_level")
                };
                let to = if a == Act::Reset { default } else { (*v + dir).clamp(1, craft::MAX_LEVEL) };
                if to != *v {
                    *v = to;
                    ui_set(&self.root, key, &to.to_string());
                    if dir != 0 {
                        self.nudge = Some(("craft", key, dir.signum() as f32, Instant::now()));
                    }
                }
            }
            CRow::Base(code) if a == Act::Accept => {
                if let Some(i) = open {
                    self.craft.base.insert(i, code.clone());
                }
            }
            CRow::BasePick => {
                let Some(i) = open else { return };
                if a == Act::Reset {
                    self.craft.base.remove(&i);
                } else if dir != 0 {
                    let Some(b) = self.craft.book() else { return };
                    let all = b.recipes[i].bases();
                    let cur = self.craft.base_code(b, i).and_then(|c| all.iter().position(|x| *x == c)).unwrap_or(0) as i64;
                    let code = all[(cur + dir).rem_euclid(all.len() as i64) as usize].clone();
                    self.craft.base.insert(i, code);
                }
            }
            CRow::Fam(fi) if a == Act::Accept => {
                if let Some(k) = self.craft.fams.as_ref().and_then(|f| f.1.get(*fi)).filter(|f| f.tiers.len() > 1).map(fam_key) {
                    if !self.craft.open.remove(&k) {
                        self.craft.open.insert(k);
                    }
                }
            }
            CRow::Tier(fi, _) if a == Act::Accept => {
                // closes the list it is in
                if let Some(k) = self.craft.fams.as_ref().and_then(|f| f.1.get(*fi)).map(fam_key) {
                    self.craft.open.remove(&k);
                    self.focus[self.tab] = self.craft_find(&CRow::Fam(*fi)).unwrap_or(0);
                    self.scroll_to_focus = true;
                }
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- help
    pub(super) fn craft_help(&self, row: &CRow) -> String {
        let c = &self.craft;
        let Some(b) = c.book() else { return String::new() };
        let fam = |i: &usize| c.fams.as_ref().and_then(|f| f.1.get(*i));
        match row {
            CRow::Find => "Show only crafts that can have a certain stat. A: pick from a list, left/right: next stat, default: any.".into(),
            CRow::ReadyOnly => "Show only recipes whose runes, gems and materials are in your shared stash. It can't check the magic item or the jewel.".into(),
            CRow::Recipe(i) => {
                let parts: Vec<String> = b.recipes[*i].inputs.iter().map(|x| if x.qty > 1 { format!("{}x {}", x.qty, x.label) } else { x.label.clone() }).collect();
                format!("{}. A: details.", parts.join(" + "))
            }
            CRow::Stat(None) => "Show every recipe again.".into(),
            CRow::Stat(Some(_)) => "A: show the crafts that can have this stat.".into(),
            CRow::Title(_) => "Put these into the Horadric Cube in the game and transmute. A or B: back to the list.".into(),
            CRow::CharLevel => "The level of the character that crafts. Half of it goes into the craft level.".into(),
            CRow::ItemLevel => "The level of the item you put in, not the level you need to wear it. With the mod's item level part on, it is the number behind the item name.".into(),
            CRow::Base(_) | CRow::BasePick => "Low bases can get higher random stats, better bases have more defense or damage. The numbers on this page are for the marked one.".into(),
            CRow::Fam(i) => {
                let Some(f) = fam(i) else { return String::new() };
                let more = if f.tiers.len() > 1 { format!(" A: show or hide all {}.", plural(f.tiers.len(), if f.kinds { "kind" } else { "size" })) } else { String::new() };
                match (f.best(), f.next()) {
                    (Some(t), Some((n, l))) if !f.kinds => format!("Best now: {}. From craft level {l}: {}.{more}", t.text, n.text),
                    (Some(t), None) if !f.kinds => format!("Best now: {}. That is also the best this base can get.{more}", t.text),
                    (None, Some((_, l))) => format!("Can't roll yet, needs craft level {l}.{more}"),
                    _ => format!("Only one of these can be on the item.{more}"),
                }
            }
            CRow::Tier(i, t) => {
                let Some(t) = fam(i).and_then(|f| f.tiers.get(*t)) else { return String::new() };
                let when = match t.when {
                    When::Now => format!("{} chance to be on the item.", percent(t.chance)),
                    When::Later(l) => format!("Needs craft level {l}."),
                    When::Never => "This base can't get it at any level.".into(),
                    When::Past => format!("Only rolls up to level {}: your craft is already better than that.", t.maxlevel),
                };
                let wear = c.fams.as_ref().and_then(|f| Some((b.base(&f.0.0)?, f.0.1))).map(|(base, lvl)| {
                    let n = craft::affix_odds(lvl).iter().position(|p| *p > 0).unwrap_or(0) as i64 + 1;
                    format!("With {} on the item you can wear it from level {} or later.", plural(n as usize, "random stat"), craft::wear_level(t.levelreq, n, base))
                });
                format!("\"{}\", stat level {}. {when} {}", t.name, t.level, wear.unwrap_or_default())
            }
            CRow::Cards(_) | CRow::Line { .. } => String::new(),
        }
    }

    // ------------------------------------------------------------- drawing
    /// Draws one row. The flag tells that clicks on the right side mean left/right.
    pub(super) fn draw_craft(&mut self, ui: &mut egui::Ui, row: &CRow, focused: bool) -> (egui::Rect, egui::Response, bool) {
        let w = ui.available_width();
        let h = match row {
            CRow::Recipe(_) => 62.0,
            CRow::Cards(i) => {
                let n = self.craft.book().map_or(0, |b| b.recipes[*i].inputs.len());
                n.div_ceil(4) as f32 * 78.0 + 6.0
            }
            CRow::Line { .. } => 30.0,
            CRow::Tier(..) => 34.0,
            CRow::Fam(_) | CRow::Stat(_) => 42.0,
            _ => ROW_H,
        };
        let sense = if row.focusable() { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
        if !ui.is_rect_visible(rect) {
            return (rect, resp, false);
        }
        let p = ui.painter_at(rect);
        if !focused && row.focusable() && resp.hovered() {
            p.rect_filled(rect, 8.0, Color32::from_rgb(36, 32, 28));
        }
        let left = rect.left_center() + Vec2::new(16.0, 0.0);
        let right = rect.right_center() - Vec2::new(16.0, 0.0);
        let label_col = if focused { Color32::WHITE } else { TEXT };
        let font = FontId::proportional(22.0);
        let mut numeric = false;
        match row {
            CRow::Find => {
                p.text(left, Align2::LEFT_CENTER, "Find by stat", font, label_col);
                let v = self.craft.stat.clone().unwrap_or_else(|| "any".into());
                draw_value(&p, right, &v, if self.craft.stat.is_some() { ACCENT } else { DIM }, focused, 0.0);
            }
            CRow::ReadyOnly => {
                p.text(left, Align2::LEFT_CENTER, "Only what I have runes and gems for", font, label_col);
                let t = ui.ctx().animate_bool_with_time(egui::Id::unique("craft_ready"), self.craft.ready_only, 0.1);
                draw_switch(&p, right, t);
            }
            CRow::Stat(s) => {
                let on = *s == self.craft.stat;
                p.text(left + Vec2::new(24.0, 0.0), Align2::LEFT_CENTER, s.as_deref().unwrap_or("Any stat"), FontId::proportional(20.0), if on { ACCENT } else { label_col });
                if on {
                    p.circle_filled(left + Vec2::new(6.0, 0.0), 5.0, ACCENT);
                }
            }
            CRow::Recipe(i) => self.draw_recipe(&p, rect, *i, label_col),
            CRow::Title(i) => {
                let Some(b) = self.craft.book() else { return (rect, resp, false) };
                let r = &b.recipes[*i];
                triangle(&p, left + Vec2::new(5.0, 0.0), 7.0, false, ACCENT);
                let x = p.text(left + Vec2::new(24.0, 0.0), Align2::LEFT_CENTER, &r.name, FontId::proportional(27.0), ACCENT).right();
                if self.craft.favs.contains(&r.name) {
                    star(&p, egui::pos2(x + 22.0, left.y), 10.0);
                }
                p.text(right, Align2::RIGHT_CENTER, "back to the list", FontId::proportional(17.0), DIM);
            }
            CRow::Cards(i) => self.draw_cards(&p, rect, *i),
            CRow::Line { text, grey, col } => {
                let x = fit(&p, left, right.x - left.x, text, 19.0, *col);
                if !grey.is_empty() && x + 60.0 < right.x {
                    fit(&p, egui::pos2(x + 20.0, left.y), right.x - x - 20.0, &format!("({grey})"), 16.0, DIM);
                }
            }
            CRow::CharLevel | CRow::ItemLevel => {
                let (label, v, key) = if *row == CRow::CharLevel {
                    ("Your character level", self.craft.char_lvl, "craft_char_level")
                } else {
                    ("Item level of the item you put in", self.craft.item_lvl, "craft_item_level")
                };
                p.text(left, Align2::LEFT_CENTER, label, font, label_col);
                draw_value(&p, right, &v.to_string(), TEXT, focused, self.nudge_offset("craft", key));
                numeric = true;
            }
            CRow::Base(_) | CRow::BasePick => {
                numeric = *row == CRow::BasePick;
                self.draw_base(&p, rect, row, focused, label_col);
            }
            CRow::Fam(fi) => {
                let Some(f) = self.craft.fams.as_ref().and_then(|f| f.1.get(*fi)) else { return (rect, resp, false) };
                let on = f.best().is_some();
                let many = f.tiers.len() > 1;
                if many {
                    let open = self.craft.open.contains(&fam_key(f));
                    p.text(left, Align2::LEFT_CENTER, if open { "−" } else { "+" }, FontId::proportional(20.0), if on { ACCENT } else { LOCKED });
                }
                let x = left.x + 22.0;
                fit(&p, egui::pos2(x, left.y), 270.0, &f.label, 20.0, if on { label_col } else { LOCKED });
                let (mid, end) = (x + 285.0, right.x - 70.0);
                let next = f.next().map(|(t, l)| if on && !f.kinds { format!("level {l}: {}", t.text) } else { format!("more from craft level {l}") });
                // the better size that is still locked gets what space is left
                let next_w = if next.is_some() { ((end - mid) * 0.45).min(400.0) } else { 0.0 };
                match f.best() {
                    Some(t) => {
                        fit(&p, egui::pos2(mid, left.y), end - mid - next_w - 12.0, &best_text(f, t), 18.0, MAGIC);
                        if let Some(n) = next {
                            fit(&p, egui::pos2(end - next_w, left.y), next_w, &n, 16.0, LOCKED);
                        }
                    }
                    None => {
                        let why = f.next().map_or("can't roll on this craft".into(), |(_, l)| format!("needs craft level {l}"));
                        fit(&p, egui::pos2(mid, left.y), end - mid, &why, 18.0, LOCKED);
                    }
                }
                p.text(right, Align2::RIGHT_CENTER, if on { percent(f.chance) } else { "–".into() }, FontId::proportional(20.0), if on { ACCENT } else { LOCKED });
            }
            CRow::Tier(fi, ti) => {
                let Some(t) = self.craft.fams.as_ref().and_then(|f| f.1.get(*fi)).and_then(|f| f.tiers.get(*ti)) else { return (rect, resp, false) };
                let now = t.when == When::Now;
                let note = match t.when {
                    When::Now => percent(t.chance),
                    When::Later(l) => format!("needs craft level {l}"),
                    When::Never => "not on this base".into(),
                    When::Past => format!("only up to level {}", t.maxlevel),
                };
                fit(&p, left + Vec2::new(46.0, 0.0), 760.0, &t.text, 18.0, if now { MAGIC } else { LOCKED });
                p.text(right, Align2::RIGHT_CENTER, note, FontId::proportional(17.0), if now { TEXT } else { LOCKED });
            }
        }
        (rect, resp, numeric)
    }

    fn draw_recipe(&mut self, p: &egui::Painter, rect: egui::Rect, i: usize, label_col: Color32) {
        let Some(b) = self.craft.book() else { return };
        let r: Recipe = b.recipes[i].clone();
        let have = self.counts().map(|n| craft::have(&r, n));
        let ready = self.counts().is_some_and(|n| craft::can_make(&r, n));
        let fav = self.craft.favs.contains(&r.name);
        let hit = self.craft.stat.as_ref().and(self.craft.hits.as_ref()).and_then(|h| h.1.get(&i)).map(|h| match (h.fixed, &h.roll) {
            (true, Some(Ok((t, c)))) => (format!("Always on it, and random on top: {t} ({})", percent(*c)), GOOD),
            (true, _) => ("Always on it".to_string(), GOOD),
            (_, Some(Ok((t, c)))) => (format!("Random: {t} ({} chance)", percent(*c)), MAGIC),
            (_, Some(Err(l))) => (format!("Random, from craft level {l}"), LOCKED),
            _ => (String::new(), DIM),
        });
        let y = rect.center().y;
        let icon = egui::Rect::from_center_size(egui::pos2(rect.left() + 38.0, y), Vec2::new(52.0, 54.0));
        self.draw_item(p, icon, r.icon.as_deref(), false);

        // runes, gems and other parts on the right; faded when the stash doesn't have them
        let mut x = rect.right() - 16.0;
        for (k, inp) in r.inputs.iter().enumerate().skip(1).rev().filter(|(_, inp)| !(r.crafted && inp.icon.as_deref() == Some("jew"))) {
            let missing = have.as_ref().and_then(|h| h[k]).is_some_and(|(h, n)| h < n);
            let area = egui::Rect::from_center_size(egui::pos2(x - 21.0, y), Vec2::splat(42.0));
            self.draw_item(p, area, inp.icon.as_deref(), missing);
            x -= 46.0;
            if inp.qty > 1 {
                x = p.text(egui::pos2(x, y), Align2::RIGHT_CENTER, format!("{}×", inp.qty), FontId::proportional(17.0), DIM).left() - 6.0;
            }
        }
        if ready {
            x = p.text(egui::pos2(x - 8.0, y), Align2::RIGHT_CENTER, "have it", FontId::proportional(16.0), GOOD).left();
        }
        let tx = rect.left() + 74.0;
        let (sub, col) = hit.unwrap_or_else(|| {
            // what is special about this piece first, then what the family shares
            let n = r.fixed.len().min(if r.crafted { 2 } else { 0 });
            let v: Vec<&str> = r.fixed[n..].iter().chain(&r.fixed[..n]).map(|l| l.text.as_str()).collect();
            (if v.is_empty() || r.section == Section::Upgrade { r.notes.first().cloned().unwrap_or_default() } else { v.join(", ") }, DIM)
        });
        let ny = if sub.is_empty() { y } else { y - 13.0 };
        let nx = fit(p, egui::pos2(tx, ny), x - tx - 40.0, &r.name, 22.0, label_col);
        if fav {
            star(p, egui::pos2(nx + 16.0, ny), 8.0);
        }
        fit(p, egui::pos2(tx, y + 14.0), x - tx - 14.0, &sub, 16.0, col);
    }

    fn draw_cards(&mut self, p: &egui::Painter, rect: egui::Rect, i: usize) {
        let Some(b) = self.craft.book() else { return };
        let r = b.recipes[i].clone();
        let have = self.counts().map(|n| craft::have(&r, n));
        let cw = rect.width() / 4.0;
        for (k, inp) in r.inputs.iter().enumerate() {
            let min = rect.min + Vec2::new((k % 4) as f32 * cw, (k / 4) as f32 * 78.0 + 3.0);
            let cell = egui::Rect::from_min_size(min, Vec2::new(cw - 8.0, 72.0));
            p.rect_filled(cell, 8.0, PANEL);
            self.draw_item(p, egui::Rect::from_min_size(cell.min + Vec2::new(6.0, 6.0), Vec2::splat(60.0)), inp.icon.as_deref(), false);
            let (tx, tw) = (cell.left() + 74.0, cell.width() - 80.0);
            let name = if inp.qty > 1 { format!("{}× {}", inp.qty, inp.label) } else { inp.label.clone() };
            let mut lines = vec![(name, 18.0, label_color(&inp.label))];
            if !inp.sub.is_empty() {
                lines.push((inp.sub.clone(), 14.0, DIM));
            }
            if let Some((h, n)) = have.as_ref().and_then(|h| h[k]) {
                lines.push((format!("in stash: {h}"), 15.0, if h >= n { GOOD } else { BAD }));
            }
            let step = 20.0;
            let mut y = cell.center().y - (lines.len() - 1) as f32 * step / 2.0;
            for (t, size, col) in lines {
                fit(p, egui::pos2(tx, y), tw, &t, size, col);
                y += step;
            }
        }
    }

    fn draw_base(&mut self, p: &egui::Painter, rect: egui::Rect, row: &CRow, focused: bool, label_col: Color32) {
        let View::Recipe(i) = self.craft.view else { return };
        let Some(b) = self.craft.book() else { return };
        let r = &b.recipes[i];
        let lvl = r.level(self.craft.char_lvl, self.craft.item_lvl);
        let picked = self.craft.fams.as_ref().map(|f| f.0.0.clone()).unwrap_or_default();
        let code = if let CRow::Base(c) = row { c.clone() } else { picked.clone() };
        let Some(x) = b.base(&code).cloned() else { return };
        let mut info = Vec::new();
        if x.defense.1 > 0 {
            info.push(format!("defense {} to {}", x.defense.0, x.defense.1));
        }
        if let Some((a, z)) = x.damage {
            info.push(format!("damage {a} to {z}"));
        }
        let needs: Vec<String> = [(x.levelreq, "level"), (x.str, "strength"), (x.dex, "dexterity")].iter().filter(|n| n.0 > 0).map(|n| format!("{} {}", n.1, n.0)).collect();
        if !needs.is_empty() {
            info.push(format!("needs {}", needs.join(", ")));
        }
        let alvl = craft::affix_level(lvl, &x);
        let best = r.bases().iter().filter_map(|c| b.base(c)).map(|y| craft::affix_level(lvl, y)).max().unwrap_or(alvl);
        let stats = format!("random stats up to level {alvl}");
        let y = rect.center().y;
        self.draw_item(p, egui::Rect::from_center_size(egui::pos2(rect.left() + 58.0, y), Vec2::new(44.0, 44.0)), Some(&code), false);
        let tx = rect.left() + 90.0;
        let col = if alvl == best { GOOD } else { TEXT };
        if let CRow::Base(_) = row {
            if code == picked {
                p.circle_filled(egui::pos2(rect.left() + 20.0, y), 6.0, ACCENT);
            } else {
                p.circle_stroke(egui::pos2(rect.left() + 20.0, y), 6.0, Stroke::new(1.5, DIM));
            }
            fit(p, egui::pos2(tx, y), 260.0, &x.name, 21.0, if code == picked { ACCENT } else { label_col });
            fit(p, egui::pos2(tx + 270.0, y), 500.0, &info.join("  ·  "), 17.0, DIM);
            p.text(egui::pos2(rect.right() - 16.0, y), Align2::RIGHT_CENTER, stats, FontId::proportional(17.0), col);
        } else {
            let e = fit(p, egui::pos2(tx, y), rect.width() - 420.0, &info.join("  ·  "), 17.0, DIM);
            p.text(egui::pos2(e + 18.0, y), Align2::LEFT_CENTER, stats, FontId::proportional(17.0), col);
            draw_value(p, egui::pos2(rect.right() - 16.0, y), &x.name, TEXT, focused, 0.0);
        }
    }
}

fn fam_key(f: &Family) -> String {
    format!("{}{}", if f.prefix { "p:" } else { "s:" }, f.label)
}
