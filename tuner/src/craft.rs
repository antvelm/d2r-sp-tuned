//! The Horadric Cube recipe book behind the Crafting tab. Read only: nothing here
//! changes the mod or a save file.
//!
//! Everything comes from the game's tables: the built mod's copy when there is one,
//! else the vanilla tables in reference/. The rolling rules (item level, affix level,
//! number of affixes, required level) follow the game's own code as reconstructed in
//! D2MOO: ITEMS_RollCraftedItem, ITEMS_RollMagicAffixesNew and ITEMS_GetRequiredLevel.

use crate::build::ljson;
use crate::build::table::{self, Res, Table};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const MAX_LEVEL: i64 = 99;
/// At most this many prefixes, and as many suffixes, on one item.
const MAX_SIDE: usize = 3;

// ------------------------------------------------------------------ tables
struct Tab {
    rows: Table,
    h: HashMap<String, usize>,
}

impl Tab {
    fn load(path: &Path, need: &[&str]) -> Res<Tab> {
        let rows = table::read_table(path)?;
        let h = table::header(&rows);
        for c in need {
            table::col(&h, c).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(Tab { rows, h })
    }
    /// Cell of a data row (0 = first row below the header); empty when there is no such cell.
    fn s(&self, row: usize, col: &str) -> &str {
        self.h.get(col).and_then(|&c| self.rows.get(row + 1)?.get(c)).map(|s| s.trim()).unwrap_or("")
    }
    fn n(&self, row: usize, col: &str) -> i64 {
        self.s(row, col).parse().unwrap_or(0)
    }
    fn len(&self) -> usize {
        self.rows.len() - 1
    }
}

const TABLES: [&str; 10] = [
    "cubemain", "magicprefix", "magicsuffix", "armor", "weapons", "misc", "itemtypes", "skills", "uniqueitems", "propertygroups",
];

/// Where the tables are read from.
#[derive(Clone, Debug, PartialEq)]
pub struct Sources {
    pub vanilla: PathBuf,
    /// The built mod's excel folder, if there is one. It only holds the tables the mod changes.
    pub built: Option<PathBuf>,
}

impl Sources {
    /// The file used for a table, and if it is the mod's.
    fn pick(&self, name: &str) -> (PathBuf, bool) {
        let f = format!("{name}.txt");
        match self.built.as_ref().map(|d| d.join(&f)).filter(|p| p.is_file()) {
            Some(p) => (p, true),
            None => (self.vanilla.join(f), false),
        }
    }
    /// Changes whenever a table does (after a build, for example).
    pub fn stamp(&self) -> Vec<(PathBuf, Option<SystemTime>)> {
        TABLES
            .iter()
            .map(|t| self.pick(t).0)
            .map(|p| (p.clone(), std::fs::metadata(&p).and_then(|m| m.modified()).ok()))
            .collect()
    }
}

// ------------------------------------------------------------------ stats
#[derive(Clone, Debug, PartialEq)]
pub struct Mod {
    pub code: String,
    pub param: String,
    pub min: i64,
    pub max: i64,
}

/// (property code, stat name, text with {} for the value). The stat name is what
/// "Find by stat" lists, so codes for the same stat share it.
const STATS: &[(&str, &str, &str)] = &[
    ("ac", "Defense", "+{} Defense"),
    ("ac%", "Enhanced Defense", "+{}% Enhanced Defense"),
    ("ac-miss", "Defense vs. Missile", "+{} Defense vs. Missile"),
    ("ac-hth", "Defense vs. Melee", "+{} Defense vs. Melee"),
    ("dmg%", "Enhanced Damage", "+{}% Enhanced Damage"),
    ("dmg-min", "Minimum Damage", "+{} Minimum Damage"),
    ("dmg-max", "Maximum Damage", "+{} Maximum Damage"),
    ("dmg-demon", "Damage to Demons", "+{}% Damage to Demons"),
    ("dmg-undead", "Damage to Undead", "+{}% Damage to Undead"),
    ("att", "Attack Rating", "+{} Attack Rating"),
    ("att%", "Attack Rating", "+{}% Attack Rating"),
    ("att-demon", "Attack Rating vs. Demons", "+{} Attack Rating against Demons"),
    ("att-undead", "Attack Rating vs. Undead", "+{} Attack Rating against Undead"),
    ("ignore-ac", "Ignore Target's Defense", "Ignore Target's Defense"),
    ("swing1", "Increased Attack Speed", "+{}% Increased Attack Speed"),
    ("swing2", "Increased Attack Speed", "+{}% Increased Attack Speed"),
    ("swing3", "Increased Attack Speed", "+{}% Increased Attack Speed"),
    ("cast1", "Faster Cast Rate", "+{}% Faster Cast Rate"),
    ("cast2", "Faster Cast Rate", "+{}% Faster Cast Rate"),
    ("cast3", "Faster Cast Rate", "+{}% Faster Cast Rate"),
    ("balance1", "Faster Hit Recovery", "+{}% Faster Hit Recovery"),
    ("balance2", "Faster Hit Recovery", "+{}% Faster Hit Recovery"),
    ("balance3", "Faster Hit Recovery", "+{}% Faster Hit Recovery"),
    ("move1", "Faster Run/Walk", "+{}% Faster Run/Walk"),
    ("move2", "Faster Run/Walk", "+{}% Faster Run/Walk"),
    ("move3", "Faster Run/Walk", "+{}% Faster Run/Walk"),
    ("block", "Chance of Blocking", "+{}% Chance of Blocking"),
    ("block2", "Faster Block Rate", "+{}% Faster Block Rate"),
    ("crush", "Crushing Blow", "{}% Chance of Crushing Blow"),
    ("deadly", "Deadly Strike", "{}% Deadly Strike"),
    ("openwounds", "Open Wounds", "{}% Chance of Open Wounds"),
    ("knock", "Knockback", "Knockback"),
    ("noheal", "Prevent Monster Heal", "Prevent Monster Heal"),
    ("lifesteal", "Life Stolen per Hit", "{}% Life Stolen per Hit"),
    ("manasteal", "Mana Stolen per Hit", "{}% Mana Stolen per Hit"),
    ("hp", "Life", "+{} Life"),
    ("mana", "Mana", "+{} Mana"),
    ("mana%", "Maximum Mana %", "+{}% Maximum Mana"),
    ("stam", "Stamina", "+{} Stamina"),
    ("regen", "Replenish Life", "Replenish Life +{}"),
    ("regen-mana", "Regenerate Mana", "Regenerate Mana {}%"),
    ("regen-stam", "Heal Stamina", "Heal Stamina +{}%"),
    ("mana-kill", "Mana after each Kill", "+{} Mana after each Kill"),
    ("demon-heal", "Life after each Demon Kill", "+{} Life after each Demon Kill"),
    ("dmg-to-mana", "Damage Goes to Mana", "{}% Damage Taken Goes to Mana"),
    ("str", "Strength", "+{} Strength"),
    ("dex", "Dexterity", "+{} Dexterity"),
    ("vit", "Vitality", "+{} Vitality"),
    ("enr", "Energy", "+{} Energy"),
    ("all-stats", "All Attributes", "+{} All Attributes"),
    ("res-all", "All Resistances", "+{}% All Resistances"),
    ("res-fire", "Fire Resist", "+{}% Fire Resist"),
    ("res-cold", "Cold Resist", "+{}% Cold Resist"),
    ("res-ltng", "Lightning Resist", "+{}% Lightning Resist"),
    ("res-pois", "Poison Resist", "+{}% Poison Resist"),
    ("res-mag", "Magic Resist", "+{}% Magic Resist"),
    ("res-pois-len", "Shorter Poison", "Poison Lasts {}% Shorter"),
    ("half-freeze", "Half Freeze Duration", "Half Freeze Duration"),
    ("red-dmg", "Damage Reduced", "Damage Reduced by {}"),
    ("red-dmg%", "Damage Reduced %", "Damage Reduced by {}%"),
    ("red-mag", "Magic Damage Reduced", "Magic Damage Reduced by {}"),
    ("thorns", "Attacker Takes Damage", "Attacker Takes {} Damage"),
    ("light", "Light Radius", "+{} Light Radius"),
    ("gold%", "Extra Gold", "+{}% Extra Gold from Monsters"),
    ("mag%", "Magic Find", "+{}% Better Chance of Magic Items"),
    ("ease", "Lower Requirements", "Requirements {}%"),
    ("stack", "Bigger Stack", "+{} Stack Size"),
    ("sock", "Sockets", "{} Sockets"),
    ("levelreq", "Required Level", "Required Level +{}"),
    ("pierce-fire", "Enemy Fire Resist", "-{}% Enemy Fire Resist"),
    ("pierce-cold", "Enemy Cold Resist", "-{}% Enemy Cold Resist"),
    ("pierce-ltng", "Enemy Lightning Resist", "-{}% Enemy Lightning Resist"),
    ("pierce-pois", "Enemy Poison Resist", "-{}% Enemy Poison Resist"),
    ("pierce-mag", "Enemy Magic Resist", "-{}% Enemy Magic Resist"),
    ("pierce-dmg", "Enemy Physical Resist", "-{}% Enemy Physical Resist"),
    ("extra-fire", "Fire Skill Damage", "+{}% Fire Skill Damage"),
    ("extra-cold", "Cold Skill Damage", "+{}% Cold Skill Damage"),
    ("extra-ltng", "Lightning Skill Damage", "+{}% Lightning Skill Damage"),
    ("extra-pois", "Poison Skill Damage", "+{}% Poison Skill Damage"),
    ("extra-mag", "Magic Skill Damage", "+{}% Magic Skill Damage"),
    ("pierce-immunity-fire", "Breaks Immunity", "Monster Fire Immunity is Broken"),
    ("pierce-immunity-cold", "Breaks Immunity", "Monster Cold Immunity is Broken"),
    ("pierce-immunity-light", "Breaks Immunity", "Monster Lightning Immunity is Broken"),
    ("pierce-immunity-poison", "Breaks Immunity", "Monster Poison Immunity is Broken"),
    ("pierce-immunity-damage", "Breaks Immunity", "Monster Physical Immunity is Broken"),
    ("pierce-immunity-magic", "Breaks Immunity", "Monster Magic Immunity is Broken"),
];

/// Stats that grow with the character: (code, stat name, param per level = 1/this, text).
const PER_LEVEL: &[(&str, &str, f64, &str)] = &[
    ("ac/lvl", "Defense", 8.0, "+{} Defense per character level"),
    ("dmg/lvl", "Maximum Damage", 8.0, "+{} Maximum Damage per character level"),
    ("att/lvl", "Attack Rating", 2.0, "+{} Attack Rating per character level"),
    ("att%/lvl", "Attack Rating", 2.0, "+{}% Attack Rating per character level"),
    ("mana/lvl", "Mana", 8.0, "+{} Mana per character level"),
    ("hp/lvl", "Life", 8.0, "+{} Life per character level"),
];

const CLASSES: &[(&str, &str)] = &[
    ("ama", "Amazon"),
    ("sor", "Sorceress"),
    ("nec", "Necromancer"),
    ("pal", "Paladin"),
    ("bar", "Barbarian"),
    ("dru", "Druid"),
    ("ass", "Assassin"),
    ("war", "Warlock"),
];

const SKILL_TABS: [&str; 24] = [
    "Bow and Crossbow Skills (Amazon)",
    "Passive and Magic Skills (Amazon)",
    "Javelin and Spear Skills (Amazon)",
    "Fire Skills (Sorceress)",
    "Lightning Skills (Sorceress)",
    "Cold Skills (Sorceress)",
    "Curses (Necromancer)",
    "Poison and Bone Skills (Necromancer)",
    "Summoning Skills (Necromancer)",
    "Combat Skills (Paladin)",
    "Offensive Auras (Paladin)",
    "Defensive Auras (Paladin)",
    "Combat Skills (Barbarian)",
    "Masteries (Barbarian)",
    "Warcries (Barbarian)",
    "Summoning Skills (Druid)",
    "Shape Shifting Skills (Druid)",
    "Elemental Skills (Druid)",
    "Traps (Assassin)",
    "Shadow Disciplines (Assassin)",
    "Martial Arts (Assassin)",
    "Demon Skills (Warlock)",
    "Eldritch Skills (Warlock)",
    "Chaos Skills (Warlock)",
];

const ELEMENTS: [(&str, &str); 3] = [("fire", "Fire"), ("cold", "Cold"), ("ltng", "Lightning")];

fn range(a: i64, b: i64) -> String {
    let (a, b) = if a.abs() <= b.abs() { (a, b) } else { (b, a) };
    if a == b { a.to_string() } else { format!("{a} to {b}") }
}

/// A number without needless zeros: 0.5, 3, 4.13.
fn short(x: f64) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Stat name and text of one property; None when the code is unknown.
fn describe(m: &Mod, skills: &HashMap<String, String>) -> Option<(String, String)> {
    let c = m.code.as_str();
    let r = range(m.min, m.max);
    let param = m.param.parse::<i64>().unwrap_or(0);
    let skill = || skills.get(&m.param).cloned().unwrap_or_else(|| m.param.clone());
    if let Some((_, l, t)) = STATS.iter().find(|s| s.0 == c) {
        return Some((l.to_string(), t.replace("{}", &r)));
    }
    if let Some((_, l, div, t)) = PER_LEVEL.iter().find(|s| s.0 == c) {
        return Some((l.to_string(), t.replace("{}", &short(param as f64 / div))));
    }
    if let Some((_, name)) = CLASSES.iter().find(|s| s.0 == c) {
        return Some(("All Skills of a Class".into(), format!("+{r} to {name} Skills")));
    }
    let of = |l: &str, t: String| Some((l.to_string(), t));
    match c {
        "skilltab" => of("Skills of one Tree", format!("+{r} to {}", SKILL_TABS.get(param as usize)?)),
        // both numbers negative: the level and the number of charges grow with the item level
        "charged" if m.min < 0 || m.max < 0 => of("Skill Charges", format!("Charges of {} (higher item level = higher skill level)", skill())),
        "charged" => of("Skill Charges", format!("Level {} {} ({} Charges)", m.max, skill(), m.min)),
        "hit-skill" => of("Casts a Skill", format!("{}% Chance to Cast Level {} {} on Striking", m.min, m.max, skill())),
        "att-skill" => of("Casts a Skill", format!("{}% Chance to Cast Level {} {} on Attack", m.min, m.max, skill())),
        "gethit-skill" => of("Casts a Skill", format!("{}% Chance to Cast Level {} {} when Struck", m.min, m.max, skill())),
        "dmg-fire" => of("Fire Damage", format!("Adds {r} Fire Damage")),
        "dmg-ltng" => of("Lightning Damage", format!("Adds {r} Lightning Damage")),
        "dmg-cold" => of("Cold Damage", format!("Adds {r} Cold Damage")),
        // stored as damage per frame / 256, lasting `param` frames (25 per second)
        "dmg-pois" => {
            let total = |v: i64| (v as f64 * param as f64 / 256.0).round() as i64;
            of("Poison Damage", format!("+{} Poison Damage over {} Seconds", range(total(m.min), total(m.max)), short(param as f64 / 25.0)))
        }
        "howl" => of("Monsters Flee", format!("Hit Makes Monsters Flee {}%", range(m.min * 100 / 128, m.max * 100 / 128))),
        "rep-dur" => of("Repairs Itself", format!("Repairs 1 Durability in {} Seconds", 100 / param.max(1))),
        "rep-quant" => of("Refills Itself", format!("Refills 1 in {} Seconds", 100 / param.max(1))),
        _ => None,
    }
}

/// Stat names and text of a set of properties that come together.
fn describe_all(mods: &[Mod], skills: &HashMap<String, String>) -> Result<(Vec<String>, String), String> {
    let (mut labels, mut texts) = (Vec::<String>::new(), Vec::<String>::new());
    let mut skip: Vec<String> = Vec::new();
    for m in mods {
        if skip.contains(&m.code) {
            continue;
        }
        // cold-min + cold-max (+ cold-len) read as one line, like in the game
        let pair = ELEMENTS.iter().find(|(e, _)| m.code == format!("{e}-min") || m.code == format!("{e}-len"));
        let (label, text) = if let Some((e, name)) = pair {
            let get = |k: &str| mods.iter().find(|x| x.code == format!("{e}-{k}"));
            let (Some(lo), Some(hi)) = (get("min"), get("max")) else { return Err(m.code.clone()) };
            skip.extend(["min", "max", "len"].map(|k| format!("{e}-{k}")));
            let side = |m: &Mod| if m.min == m.max { m.min.to_string() } else { format!("({})", range(m.min, m.max)) };
            let slow = get("len").map(|l| format!(", Slows {} s", short(l.max as f64 / 25.0))).unwrap_or_default();
            (format!("{name} Damage"), format!("Adds {} to {} {name} Damage{slow}", side(lo), side(hi)))
        } else {
            describe(m, skills).ok_or_else(|| m.code.clone())?
        };
        if !labels.contains(&label) {
            labels.push(label);
        }
        texts.push(text);
    }
    Ok((labels, texts.join(", ")))
}

// ------------------------------------------------------------------ items
#[derive(Clone, Debug, Default)]
pub struct Base {
    pub code: String,
    pub name: String,
    /// The game's "quality level" of the base item.
    pub qlvl: i64,
    pub levelreq: i64,
    pub str: i64,
    pub dex: i64,
    /// Bonus to the affix level (circlets, staves, wands, orbs).
    pub magic_lvl: i64,
    types: [String; 2],
    /// Normal, exceptional and elite version.
    pub tiers: [String; 3],
    pub defense: (i64, i64),
    pub damage: Option<(i64, i64)>,
    sockets: i64,
    spawnable: bool,
    quest: bool,
    stash_stack: bool,
}

#[derive(Default)]
struct Types {
    parents: HashMap<String, [String; 2]>,
    class: HashMap<String, String>,
}

impl Types {
    fn is(&self, t: &str, want: &str) -> bool {
        !t.is_empty() && (t == want || self.parents.get(t).is_some_and(|p| p.iter().any(|x| self.is(x, want))))
    }
    fn item_is(&self, b: &Base, want: &str) -> bool {
        want == "any" || b.types.iter().any(|t| self.is(t, want))
    }
}

#[derive(Clone, Debug)]
pub struct Affix {
    pub prefix: bool,
    pub name: String,
    pub level: i64,
    pub maxlevel: i64,
    pub levelreq: i64,
    class_only: String,
    freq: i64,
    group: i64,
    itypes: Vec<String>,
    etypes: Vec<String>,
    is_sockets: bool,
    /// Stat names, for grouping and "Find by stat".
    pub stats: Vec<String>,
    pub text: String,
}

// ------------------------------------------------------------------ recipes
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    HitPower,
    Blood,
    Caster,
    Safety,
    Reroll,
    Sockets,
    Upgrade,
    Repair,
    Magic,
    Sunder,
    Special,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::HitPower => "Hit Power crafts: Frost Nova when struck, attacker takes damage",
            Section::Blood => "Blood crafts: life steal and life",
            Section::Caster => "Caster crafts: mana and mana regeneration",
            Section::Safety => "Safety crafts: less damage taken",
            Section::Reroll => "Re-roll an item",
            Section::Sockets => "Sockets",
            Section::Upgrade => "Upgrade an item to a better base",
            Section::Repair => "Repair and recharge",
            Section::Magic => "Make a certain item",
            Section::Sunder => "Sunder charms",
            Section::Special => "Portals and token",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Input {
    pub label: String,
    /// Small print: other accepted items, or a condition.
    pub sub: String,
    pub icon: Option<String>,
    pub qty: u32,
    /// Item codes that count, when the game keeps them stacked in the shared stash.
    codes: Vec<String>,
    /// Item codes of accepted gear (the first ingredient of a craft).
    bases: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    /// What the unmodded game gives, when it is different.
    pub vanilla: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub section: Section,
    pub name: String,
    pub icon: Option<String>,
    pub inputs: Vec<Input>,
    /// Stats that are always on the result.
    pub fixed: Vec<Line>,
    fixed_stats: HashSet<String>,
    pub notes: Vec<String>,
    pub crafted: bool,
    /// Fixed item level, or shares (percent) of the character's and the item's level.
    lvl: i64,
    plvl: i64,
    ilvl: i64,
    keeps_item: bool,
}

impl Recipe {
    /// The gear that can go in, for a craft.
    pub fn bases(&self) -> &[String] {
        self.inputs.first().map(|i| i.bases.as_slice()).unwrap_or(&[])
    }
    /// Does the result depend on the character's or the item's level?
    pub fn uses_levels(&self) -> (bool, bool) {
        let on = !self.keeps_item && self.lvl == 0;
        (on && self.plvl > 0, on && self.ilvl > 0)
    }
    /// Item level of the result.
    pub fn level(&self, char_lvl: i64, item_lvl: i64) -> i64 {
        if self.lvl > 0 {
            return self.lvl.min(MAX_LEVEL);
        }
        // each half is rounded down by itself
        (char_lvl * self.plvl / 100 + item_lvl * self.ilvl / 100).clamp(1, MAX_LEVEL)
    }
    /// The level rule in words.
    pub fn level_rule(&self) -> Option<String> {
        if self.keeps_item {
            return None;
        }
        if self.lvl > 0 {
            return Some(format!("The new item always has item level {}.", self.lvl));
        }
        Some(match (self.plvl, self.ilvl) {
            (0, 0) => "The new item always has item level 1.".into(),
            (0, 100) => "The item level stays the same.".into(),
            (p, 0) => format!("Item level = {p}% of your character level."),
            (0, i) => format!("Item level = {i}% of the old item's level."),
            (p, i) => format!("Item level = {p}% of your character level + {i}% of the old item's level."),
        })
    }
}

/// How many of each number of random affixes (1, 2, 3, 4) a craft gets, in percent.
pub fn affix_odds(level: i64) -> [u32; 4] {
    match level {
        ..=30 => [40, 20, 20, 20],
        31..=50 => [0, 60, 20, 20],
        51..=70 => [0, 0, 80, 20],
        _ => [0, 0, 0, 100],
    }
}

/// The highest affix level an item of this level can get.
pub fn affix_level(level: i64, base: &Base) -> i64 {
    let l = level.max(base.qlvl);
    let a = if base.magic_lvl > 0 {
        l + base.magic_lvl
    } else {
        let half = base.qlvl / 2;
        if l < MAX_LEVEL - half { l - half } else { 2 * l - MAX_LEVEL }
    };
    a.clamp(1, MAX_LEVEL)
}

/// The lowest craft level at which an affix of `want` can roll on this base.
pub fn level_for(want: i64, base: &Base) -> Option<i64> {
    (1..=MAX_LEVEL).find(|l| affix_level(*l, base) >= want)
}

/// Level a character needs to wear a craft with `count` random affixes.
pub fn wear_level(highest_affix_req: i64, count: i64, base: &Base) -> i64 {
    (highest_affix_req + 10 + 3 * count).min(MAX_LEVEL - 1).max(base.levelreq)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    Now,
    /// From this craft level.
    Later(i64),
    /// Not on this base at any craft level.
    Never,
    /// The affix level is already too high for it.
    Past,
}

#[derive(Clone, Debug)]
pub struct Tier {
    pub name: String,
    pub text: String,
    pub level: i64,
    pub maxlevel: i64,
    pub levelreq: i64,
    pub when: When,
    /// 0..1: how likely it is on the finished item.
    pub chance: f64,
}

/// All sizes of the same stat.
#[derive(Clone, Debug)]
pub struct Family {
    pub prefix: bool,
    pub label: String,
    pub tiers: Vec<Tier>,
    pub chance: f64,
    /// Different skills or classes rather than sizes of one stat.
    pub kinds: bool,
}

impl Family {
    /// The best size that can roll now.
    pub fn best(&self) -> Option<&Tier> {
        self.tiers.iter().filter(|t| t.when == When::Now).max_by_key(|t| t.level)
    }
    /// The next better size, and the craft level it needs.
    pub fn next(&self) -> Option<(&Tier, i64)> {
        self.tiers.iter().filter_map(|t| if let When::Later(l) = t.when { Some((t, l)) } else { None }).min_by_key(|x| x.1)
    }
}

// ------------------------------------------------------------------ the book
pub struct Book {
    pub recipes: Vec<Recipe>,
    affixes: Vec<Affix>,
    items: HashMap<String, Base>,
    types: Types,
    assets: HashMap<String, String>,
    /// Which tables this was read from, in words.
    pub source: String,
}

fn cell_list(s: &str) -> Vec<String> {
    s.trim_matches('"').split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Item types as they are used in recipes: (type, name, item whose icon stands for it).
const TYPE_NAMES: &[(&str, &str, &str)] = &[
    ("any", "item", ""),
    ("weap", "weapon", "lsd"),
    ("armo", "armor", "brs"),
    ("tors", "body armor", "brs"),
    ("helm", "helmet", "hlm"),
    ("shld", "shield", "lrg"),
    ("shie", "shield", "lrg"),
    ("amul", "Amulet", "amu"),
    ("ring", "Ring", "rin"),
    ("blun", "blunt weapon", "mac"),
    ("axe", "axe", "axe"),
    ("rod", "staff, wand or scepter", "sst"),
    ("spea", "spear or javelin", "spr"),
    ("swor", "sword", "lsd"),
    ("knif", "dagger", "dgr"),
    ("staf", "staff", "sst"),
    ("belt", "belt", "mbl"),
    ("pole", "polearm", "hal"),
    ("hpot", "Healing Potion", "hp5"),
    ("mpot", "Mana Potion", "mp5"),
    ("gem0", "chipped gem", "gcv"),
    ("gem1", "flawed gem", "gfv"),
    ("gem2", "normal gem", "gsv"),
    ("gem3", "flawless gem", "gzv"),
    ("gem4", "perfect gem", "gpv"),
    ("gemz", "skull", "sku"),
    ("gemr", "ruby", "gsr"),
    ("gemd", "diamond", "gsw"),
];

/// The tables call these by their job; the game shows these names.
const ITEM_NAMES: &[(&str, &str)] = &[
    ("jew", "Jewel"),
    ("kri", "Kris"),
    ("7fb", "Colossus Sword"),
    ("ceh", "Charged Essence of Hatred"),
    ("ua1", "Talic's Anguish"),
    ("ua2", "Korlic's Pain"),
    ("ua3", "Madawc's Ire"),
    ("ua4", "Bul-Kathos' Nightmare"),
    ("ua5", "Worusk's End"),
];

/// Outputs left out: they are on the Upgrade tab, or nobody needs a guide for them.
const SKIPPED: [&str; 9] = ["hst", "qf2", "rvl", "rvs", "yps", "aqv", "cqv", "tax", "jav"];

impl Book {
    pub fn load(src: &Sources, items_json: &Path) -> Res<Book> {
        let mod_cols: Vec<String> = (1..=5).flat_map(|i| ["", " param", " min", " max"].map(|k| format!("mod {i}{k}"))).collect();
        let mut cube_cols: Vec<&str> = vec!["description", "enabled", "min diff", "firstLadderSeason", "output", "lvl", "plvl", "ilvl"];
        cube_cols.extend(mod_cols.iter().map(String::as_str));
        const AFFIX: &[&str] = &[
            "Name", "spawnable", "rare", "level", "maxlevel", "levelreq", "classspecific", "frequency", "group", "mod1code", "mod1param",
            "mod1min", "mod1max", "mod3code", "itype1", "itype7", "etype1", "etype5",
        ];
        const ITEM: &[&str] = &["name", "code", "level", "levelreq", "type", "spawnable"];
        let need = |t: &str| -> Vec<&str> {
            match t {
                "cubemain" => cube_cols.clone(),
                "magicprefix" | "magicsuffix" => AFFIX.to_vec(),
                "armor" | "weapons" => [ITEM, &["normcode", "ubercode", "ultracode", "magic lvl", "gemsockets", "reqstr"]].concat(),
                "misc" => ITEM.to_vec(),
                "itemtypes" => vec!["Code", "Equiv1", "Equiv2", "Class"],
                "skills" => vec!["skill", "*Id"],
                "uniqueitems" => vec!["index", "code", "prop1", "par1", "min1", "max1"],
                _ => vec!["code", "Prop1", "ModMin1", "ModMax1"],
            }
        };
        let mut t: HashMap<&str, Tab> = HashMap::new();
        let mut from_mod = Vec::new();
        for name in TABLES {
            let (path, is_mod) = src.pick(name);
            if is_mod {
                from_mod.push(name);
            }
            t.insert(name, Tab::load(&path, &need(name))?);
        }
        let vanilla_cube = if from_mod.contains(&"cubemain") { Tab::load(&src.vanilla.join("cubemain.txt"), &cube_cols).ok() } else { None };

        let sk = &t["skills"];
        let mut skills: HashMap<String, String> = (0..sk.len()).map(|r| (sk.s(r, "*Id").to_string(), sk.s(r, "skill").to_string())).collect();
        for (id, was, name) in [("234", "Eruption", "Fissure"), ("393", "Sigil Lethargy", "Sigil: Lethargy"), ("396", "Sigil Rancor", "Sigil: Rancor")] {
            if skills.get(id).is_some_and(|s| s == was) {
                skills.insert(id.into(), name.into());
            }
        }

        let mut b = Book {
            recipes: Vec::new(),
            affixes: Vec::new(),
            items: read_items(&t),
            types: read_types(&t["itemtypes"]),
            assets: read_assets(items_json),
            source: match (from_mod.contains(&"cubemain"), from_mod.contains(&"magicprefix")) {
                (true, true) => "Numbers from your built mod.".into(),
                (true, false) => "Fixed stats from your built mod, random stats as in the normal game (the mod doesn't change them).".into(),
                _ => "Numbers from the normal game (no built mod with cube recipes found).".into(),
            },
        };
        for (name, prefix) in [("magicprefix", true), ("magicsuffix", false)] {
            let tab = &t[name];
            for r in 0..tab.len() {
                if tab.s(r, "spawnable") == "1" && tab.s(r, "rare") == "1" && tab.n(r, "frequency") > 0 && !tab.s(r, "mod1code").is_empty() {
                    b.affixes.push(read_affix(tab, r, prefix, &skills)?);
                }
            }
        }
        let mut order = Vec::new();
        for r in 0..t["cubemain"].len() {
            if let Some(rec) = b.read_recipe(&t, vanilla_cube.as_ref(), r, &skills)? {
                order.push(rec);
            }
        }
        order.sort_by_key(|r| r.section); // stable: table order within a section
        b.recipes = order;
        Ok(b)
    }

    pub fn base(&self, code: &str) -> Option<&Base> {
        self.items.get(code)
    }

    /// Icon files to try, below data/hd/global/ui/items/.
    pub fn icon_files(&self, code: &str) -> Vec<String> {
        let asset = match code {
            "jew" => "gem/perfect_diamond2", // the plain asset is the diamond gem; jewels are its variants
            _ => match self.assets.get(code) {
                Some(a) => a,
                None => return Vec::new(),
            },
        };
        ["misc", "armor", "weapon"].iter().map(|d| format!("{d}/{asset}.sprite")).collect()
    }

    fn read_recipe(&self, t: &HashMap<&str, Tab>, vanilla: Option<&Tab>, r: usize, skills: &HashMap<String, String>) -> Res<Option<Recipe>> {
        let c = &t["cubemain"];
        if c.s(r, "enabled") != "1" {
            return Ok(None); // switched off in the game
        }
        let output = cell_list(c.s(r, "output"));
        let Some(out) = output.first().cloned() else { return Ok(None) };
        if SKIPPED.contains(&out.as_str()) || crate::upgrade::Stone::from_code(&out).is_some() {
            return Ok(None);
        }
        let flag = |f: &str| output.iter().any(|x| x == f);
        let crafted = flag("crf");
        let inputs: Vec<Input> = (1..=7)
            .map(|i| cell_list(c.s(r, &format!("input {i}"))))
            .filter(|v| !v.is_empty())
            .map(|v| self.read_input(&v, &t["uniqueitems"]))
            .collect();
        let desc = c.s(r, "description");
        let result = desc.rsplit("->").next().unwrap_or(desc).trim();

        // stats
        let mods = |tab: &Tab| -> Vec<Mod> {
            (1..=5)
                .filter(|i| !tab.s(r, &format!("mod {i}")).is_empty())
                .map(|i| Mod {
                    code: tab.s(r, &format!("mod {i}")).into(),
                    param: tab.s(r, &format!("mod {i} param")).into(),
                    min: tab.n(r, &format!("mod {i} min")),
                    max: tab.n(r, &format!("mod {i} max")),
                })
                .collect()
        };
        let bad = |code: String| format!("cube recipe \"{result}\": unknown stat {code}");
        let old = vanilla.filter(|v| v.s(r, "description") == desc).map(mods).unwrap_or_default();
        let (mut fixed, mut fixed_stats) = (Vec::new(), HashSet::new());
        for (i, m) in mods(c).iter().enumerate() {
            let (label, text) = describe(m, skills).ok_or_else(|| bad(m.code.clone()))?;
            let was = old.get(i).filter(|o| o.code == m.code && *o != m).and_then(|o| describe(o, skills)).map(|d| d.1);
            fixed.push(Line { text, vanilla: was });
            fixed_stats.insert(label);
        }
        // a named affix, such as Prismatic on the amulet
        for (key, table) in [("pre=", "magicprefix"), ("suf=", "magicsuffix")] {
            if let Some(i) = output.iter().find_map(|x| x.strip_prefix(key)).and_then(|n| n.parse::<usize>().ok()) {
                let (stats, text) = describe_all(&affix_mods(&t[table], i), skills).map_err(bad)?;
                fixed.push(Line { text: format!("{text}  (\"{}\")", t[table].s(i, "Name")), vanilla: None });
                fixed_stats.extend(stats);
            }
        }

        let lvl = c.n(r, "lvl");
        let keeps_item = out == "useitem";
        let first = inputs.first().map(|i| i.label.clone()).unwrap_or_default();
        let mut notes = Vec::new();
        let mut icon = inputs.first().and_then(|i| i.icon.clone());
        let (section, name) = if crafted {
            let section = match result.split(' ').next().unwrap_or("") {
                "Hit" => Section::HitPower,
                "Blood" => Section::Blood,
                "Caster" => Section::Caster,
                "Safety" => Section::Safety,
                x => return Err(format!("unknown craft family \"{x}\"")),
            };
            (section, result.replace(" Body", " Body Armor"))
        } else if let Some(unique) = out.strip_prefix("Crafted ") {
            let u = &t["uniqueitems"];
            let row = (0..u.len()).find(|&i| u.s(i, "index") == out).ok_or_else(|| format!("unique item \"{out}\" not found"))?;
            icon = Some(u.s(row, "code").to_string());
            for i in 1..=12 {
                let code = u.s(row, &format!("prop{i}"));
                if code.is_empty() {
                    continue;
                }
                if code.contains("-Affix") && !self.has_group(&t["propertygroups"], code) {
                    continue; // the table names a group that doesn't exist (Gelid-Affix5): it gives nothing
                }
                if let Some(text) = self.group_text(&t["propertygroups"], code, skills).map_err(bad)? {
                    fixed.push(Line { text, vanilla: None });
                    continue;
                }
                let m = Mod {
                    code: code.into(),
                    param: u.s(row, &format!("par{i}")).into(),
                    min: u.n(row, &format!("min{i}")),
                    max: u.n(row, &format!("max{i}")),
                };
                let (label, text) = describe(&m, skills).ok_or_else(|| bad(m.code.clone()))?;
                fixed.push(Line { text: text.replace("+-", "-"), vanilla: None });
                fixed_stats.insert(label);
            }
            notes.push(format!("Turns a Latent {unique} into a better one: the penalty to you is fixed and it gets random bonuses."));
            (Section::Sunder, format!("Renewed {unique}"))
        } else {
            self.name_other(&out, &output, result, &first, &inputs, &mut icon, &mut notes)
        };
        if !fixed.is_empty() && output.iter().any(|x| x.starts_with("pre=")) {
            notes.push("It can also get one random suffix.".into());
        }
        if output.iter().any(|x| x.starts_with("suf=")) {
            notes.push("It can also get one random prefix. The base item stays the same.".into());
        }
        if c.n(r, "min diff") == 2 {
            notes.push("Works on Hell difficulty only.".into());
        }
        if !c.s(r, "firstLadderSeason").is_empty() {
            notes.push("Added in patch 2.4 for Ladder seasons 1-2. The tuner can't tell if the game allows it offline: try it with a cheap item first.".into());
        }
        Ok(Some(Recipe {
            section,
            name,
            icon,
            inputs,
            fixed,
            fixed_stats,
            notes,
            crafted,
            lvl,
            plvl: c.n(r, "plvl"),
            ilvl: c.n(r, "ilvl"),
            keeps_item: keeps_item || section == Section::Special || section == Section::Sunder,
        }))
    }

    /// Section, name and notes of a recipe that isn't a craft.
    #[allow(clippy::too_many_arguments)]
    fn name_other(
        &self,
        out: &str,
        flags: &[String],
        result: &str,
        first: &str,
        inputs: &[Input],
        icon: &mut Option<String>,
        notes: &mut Vec<String>,
    ) -> (Section, String) {
        let has = |f: &str| flags.iter().any(|x| x == f);
        let mut note = |s: &str| notes.push(s.to_string());
        let thing = first.to_lowercase();
        if has("exc") || has("eli") {
            note("Keeps all its stats. The new base needs more strength and level.");
            let to = if has("exc") { "exceptional" } else { "elite" };
            return (Section::Upgrade, format!("{} to {to}", cap(&thing)));
        }
        if has("rch") || has("rep") {
            let what = thing.replace("any ", "");
            return (Section::Repair, format!("{} {what}", if has("rch") { "Repair and recharge" } else { "Repair" }));
        }
        if has("uns") {
            note("The runes, gems and jewels inside are destroyed. A runeword is lost too, the item stays.");
            return (Section::Sockets, "Empty the sockets of an item".into());
        }
        match result {
            "Re-rolled Magic Item" => {
                note("Same item with new random magic stats. The old stats are gone.");
                (Section::Reroll, "Re-roll a magic item".into())
            }
            "1 Low Quality Rare Item" => {
                note("Same item with new random rare stats. The level drops a lot, so mostly weak stats.");
                (Section::Reroll, "Re-roll a rare item (cheap, low level)".into())
            }
            "1 High Quality Rare Item" => {
                note("Same item with new random rare stats. Costs a Stone of Jordan.");
                (Section::Reroll, "Re-roll a rare item (high level)".into())
            }
            "Add 1 Socket to Rare Item" => (Section::Sockets, "Add 1 socket to a rare item".into()),
            r if r.starts_with("Socketed Magic") => {
                note("Also re-rolls the magic stats of the weapon.");
                let gems = inputs.last().map(|i| i.label.to_lowercase()).unwrap_or_default();
                (Section::Sockets, format!("Magic weapon with sockets (3 {gems}s)"))
            }
            r if r.starts_with("Socketed ") => {
                note("Rolls 1 to 6. If that is more than the item can have, you get its maximum.");
                note("Only works on a normal (white or grey) item without sockets, not on superior or low quality.");
                (Section::Sockets, format!("Add sockets to a {thing}").replace("a normal body", "normal body"))
            }
            "Normal Weapon" | "Normal Armor" => {
                note("With item level 1 it can only get a few sockets later.");
                (Section::Upgrade, format!("{first} to normal"))
            }
            "Magic Amulet" | "Magic Ring" => {
                *icon = Some(if out == "amu" { "amu" } else { "rin" }.into());
                (Section::Magic, format!("{result} (from 3 {thing}s)"))
            }
            "Magic Shield of Spikes" | "Sword of the Leech" | "Savage Polearm" => {
                if out == "pole" {
                    *icon = Some("hal".into());
                    note("You get a random polearm.");
                }
                (Section::Magic, result.into())
            }
            "Portal to The Secret Cow Level" => {
                note("Use the cube in the Rogue Encampment (Act 1). You must have killed Baal on this difficulty.");
                (Section::Special, "Portal: Secret Cow Level".into())
            }
            r if r.starts_with("Portal to Matron") => {
                note("Opens Matron's Den, Forgotten Sands or Furnace of Pain, at random.");
                note("Use the cube in Harrogath (Act 5) on Hell.");
                (Section::Special, "Portal: Uber bosses (3 keys)".into())
            }
            r if r.starts_with("Portal to Tristram") => {
                note("Uber Mephisto, Uber Diablo and Uber Baal. They drop the Hellfire Torch.");
                note("Use the cube in Harrogath (Act 5) on Hell.");
                (Section::Special, "Portal: Uber Tristram".into())
            }
            r if r.starts_with("Portal to Colossal") => (Section::Special, "Portal: Colossal Summit".into()),
            "Token of Absolution" => {
                *icon = Some(out.into());
                note("Right-click the token to get all your skill and stat points back.");
                (Section::Special, result.into())
            }
            _ => (Section::Magic, result.trim_start_matches("1 ").into()),
        }
    }

    fn has_group(&self, g: &Tab, code: &str) -> bool {
        (0..g.len()).any(|r| g.s(r, "code") == code)
    }

    /// "One of: ..." for a random property group; None when `code` isn't one.
    fn group_text(&self, g: &Tab, code: &str, skills: &HashMap<String, String>) -> Result<Option<String>, String> {
        let Some(row) = (0..g.len()).find(|&r| g.s(r, "code") == code) else { return Ok(None) };
        let mut v = Vec::new();
        for i in 1..=8 {
            let m = Mod {
                code: g.s(row, &format!("Prop{i}")).into(),
                param: g.s(row, &format!("PropParam{i}")).into(),
                min: g.n(row, &format!("ModMin{i}")),
                max: g.n(row, &format!("ModMax{i}")),
            };
            if !m.code.is_empty() {
                v.push(describe(&m, skills).ok_or(m.code)?.1);
            }
        }
        Ok(Some(format!("One of: {}", v.join("  or  "))))
    }

    fn read_input(&self, cell: &[String], uniques: &Tab) -> Input {
        let code = cell[0].as_str();
        let has = |f: &str| cell.iter().skip(1).any(|x| x == f);
        let qty = cell.iter().find_map(|x| x.strip_prefix("qty=")).and_then(|n| n.parse().ok()).unwrap_or(1);
        let mut subs: Vec<String> = Vec::new();
        let (mut bases, mut codes) = (Vec::new(), Vec::new());
        let (name, icon);
        // like the game: a type first ("axe" is any axe), then an item, then a unique
        if let Some((_, n, ic)) = TYPE_NAMES.iter().find(|x| x.0 == code) {
            name = n.to_string();
            icon = Some(ic.to_string()).filter(|s| !s.is_empty());
            let mut v: Vec<&Base> = self.items.values().filter(|b| b.spawnable && !b.quest && self.types.item_is(b, code)).collect();
            v.sort_by(|a, b| (a.qlvl, &a.code).cmp(&(b.qlvl, &b.code)));
            if code == "blun" {
                subs.push("mace, club, hammer, staff, wand or scepter".into());
            }
            if code.starts_with("gem") {
                if v.iter().all(|b| b.stash_stack) {
                    codes = v.iter().map(|b| b.code.clone()).collect();
                }
                subs.push("any kind".into());
            } else if code != "any" {
                bases = v.iter().map(|b| b.code.clone()).collect();
            }
        } else if let Some(b) = self.items.get(code) {
            name = b.name.clone();
            icon = Some(code.to_string());
            if b.stash_stack {
                codes.push(code.to_string());
            }
            bases.push(code.to_string());
            if has("upg") {
                let more: Vec<&Base> = b.tiers[1..].iter().filter(|c| *c != code).filter_map(|c| self.items.get(c)).collect();
                subs.push(format!("or {}", more.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ")));
                bases.extend(more.iter().map(|b| b.code.clone()));
            }
        } else {
            let row = (0..uniques.len()).find(|&i| uniques.s(i, "index") == code);
            name = code.replace("PreCrafted ", "Latent ").replace("The Stone", "Stone");
            icon = row.map(|r| uniques.s(r, "code").to_string());
        }
        let quality = [("low", "Low quality"), ("nor", "Normal"), ("mag", "Magic"), ("rar", "Rare"), ("uni", "Unique"), ("set", "Set")]
            .iter()
            .find(|q| has(q.0))
            .map(|q| q.1);
        for (f, s) in [("bas", "normal base"), ("exc", "exceptional base"), ("nos", "without sockets"), ("sock", "with sockets"), ("noe", "not ethereal")] {
            if has(f) {
                subs.push(s.into());
            }
        }
        let label = match quality {
            Some(q) => format!("{q} {name}"),
            None if TYPE_NAMES.iter().any(|x| x.0 == code) && !code.starts_with("gem") => format!("Any {name}"),
            None => cap(&name),
        };
        Input { label, sub: subs.join(", "), icon, qty, codes, bases }
    }

    // -------------------------------------------------------------- random affixes
    fn fits(&self, a: &Affix, b: &Base) -> bool {
        // a class item (an Amazon spear) only takes affixes for its own class
        let class = self.types.class.get(&b.types[0]).map(String::as_str).unwrap_or("");
        (a.class_only.is_empty() || class.is_empty() || class == a.class_only)
            && (!a.is_sockets || b.sockets > 0)
            && a.itypes.iter().any(|t| self.types.item_is(b, t))
            && !a.etypes.iter().any(|t| self.types.item_is(b, t))
    }

    /// Everything that can roll on a craft of `base`, grouped by stat: prefixes first,
    /// most likely first, what can't roll at this craft level last.
    pub fn families(&self, base: &Base, craft_level: i64) -> Vec<Family> {
        let alvl = affix_level(craft_level, base);
        let pool: Vec<&Affix> = self.affixes.iter().filter(|a| self.fits(a, base)).collect();
        let live = |a: &Affix| a.level <= alvl && (a.maxlevel == 0 || alvl <= a.maxlevel);
        let chance = chances(&pool, &live, base.magic_lvl > 0, affix_odds(craft_level));
        let mut by: BTreeMap<(bool, String), Family> = BTreeMap::new();
        for (a, c) in pool.iter().zip(chance) {
            let label = a.stats.join(" + ");
            let f = by.entry((!a.prefix, label.clone())).or_insert_with(|| Family {
                prefix: a.prefix,
                kinds: ["Skills of one Tree", "All Skills of a Class", "Skill Charges", "Casts a Skill"].contains(&label.as_str()),
                label,
                tiers: Vec::new(),
                chance: 0.0,
            });
            let when = if live(a) {
                When::Now
            } else if a.level > alvl {
                level_for(a.level, base).map_or(When::Never, When::Later)
            } else {
                When::Past
            };
            f.chance += c;
            f.tiers.push(Tier {
                name: a.name.clone(),
                text: a.text.clone(),
                level: a.level,
                maxlevel: a.maxlevel,
                levelreq: a.levelreq,
                when,
                chance: c,
            });
        }
        let mut v: Vec<Family> = by.into_values().collect();
        for f in &mut v {
            f.tiers.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.text.cmp(&b.text)));
        }
        v.sort_by(|a, b| b.prefix.cmp(&a.prefix).then(b.chance.total_cmp(&a.chance)));
        v
    }

    /// Every stat a craft can have, for "Find by stat".
    pub fn all_stats(&self) -> Vec<String> {
        let crafts = || self.recipes.iter().filter(|r| r.crafted);
        let mut v: Vec<String> = crafts().flat_map(|r| r.fixed_stats.iter().cloned()).collect();
        let mut codes: Vec<&String> = crafts().flat_map(|r| r.bases()).collect();
        codes.sort();
        codes.dedup();
        for b in codes.iter().filter_map(|c| self.items.get(*c)) {
            v.extend(self.affixes.iter().filter(|a| self.fits(a, b)).flat_map(|a| a.stats.iter().cloned()));
        }
        v.sort();
        v.dedup();
        v
    }

    pub fn has_fixed(&self, r: &Recipe, stat: &str) -> bool {
        r.fixed_stats.contains(stat)
    }

    /// Can this stat roll at random on the craft, at any level?
    pub fn can_roll(&self, r: &Recipe, stat: &str) -> bool {
        r.crafted
            && r.bases().iter().filter_map(|c| self.items.get(c)).any(|b| {
                self.affixes.iter().any(|a| a.stats.iter().any(|s| s == stat) && self.fits(a, b) && level_for(a.level, b).is_some())
            })
    }
}

/// Runes, gems and materials: (have, needed) per ingredient, None for gear, which the
/// tuner can't see. Things used by one ingredient don't count for the next.
pub fn have(r: &Recipe, counts: &BTreeMap<String, u32>) -> Vec<Option<(u32, u32)>> {
    let mut left = counts.clone();
    let mut out = vec![None; r.inputs.len()];
    let mut order: Vec<usize> = (0..r.inputs.len()).filter(|&i| !r.inputs[i].codes.is_empty()).collect();
    order.sort_by_key(|&i| r.inputs[i].codes.len()); // "any gem" takes what the exact ones leave
    for i in order {
        let inp = &r.inputs[i];
        out[i] = Some((inp.codes.iter().filter_map(|c| left.get(c)).sum(), inp.qty));
        let mut need = inp.qty;
        for c in &inp.codes {
            if let Some(n) = left.get_mut(c) {
                let take = need.min(*n);
                *n -= take;
                need -= take;
            }
        }
    }
    out
}

/// All runes, gems and materials are in the stash (and the recipe has any).
pub fn can_make(r: &Recipe, counts: &BTreeMap<String, u32>) -> bool {
    let h = have(r, counts);
    h.iter().any(Option::is_some) && h.iter().flatten().all(|(have, need)| have >= need)
}

/// How likely each affix is on the finished item, by playing the game's own steps many
/// times: pick the number of affixes, for each toss a coin for prefix or suffix (at most 3
/// of each), then draw by frequency among those whose group isn't on the item yet.
fn chances(pool: &[&Affix], live: &dyn Fn(&Affix) -> bool, by_level: bool, odds: [u32; 4]) -> Vec<f64> {
    const RUNS: u32 = 30_000;
    // (index, group, weight) per side, in table order
    let mut sides: [Vec<(usize, i64, i64)>; 2] = Default::default();
    for (i, a) in pool.iter().enumerate().filter(|(_, a)| live(a)) {
        // bases with a magic level prefer high affixes
        let w = if by_level { a.freq * a.level } else { a.freq };
        sides[usize::from(!a.prefix)].push((i, a.group, w));
    }
    let mut hits = vec![0u32; pool.len()];
    let mut seed = 0x9e37_79b9_7f4a_7c15u64; // fixed, so the numbers don't flicker
    let mut rnd = |n: i64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        // the plain shift generator repeats patterns in its low bits: mix, then use the high ones
        ((seed.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) % n as u64) as i64
    };
    for _ in 0..RUNS {
        let mut roll = rnd(100) as u32;
        let count = odds.iter().position(|&p| if roll < p { true } else { roll -= p; false }).unwrap_or(3) + 1;
        let mut got: Vec<i64> = Vec::with_capacity(4);
        let mut used = [0usize; 2];
        for _ in 0..count {
            let mut s = rnd(2) as usize;
            if used[s] == MAX_SIDE {
                s = 1 - s;
            }
            let total: i64 = sides[s].iter().filter(|e| !got.contains(&e.1)).map(|e| e.2).sum();
            if total == 0 {
                continue;
            }
            // 0..=total like the game: one more than there are, which goes to the last row
            let mut x = rnd(total + 1);
            let mut pick = (0, 0);
            for e in sides[s].iter().filter(|e| !got.contains(&e.1)) {
                pick = (e.0, e.1);
                x -= e.2;
                if x < 0 {
                    break;
                }
            }
            hits[pick.0] += 1;
            got.push(pick.1);
            used[s] += 1;
        }
    }
    hits.iter().map(|h| *h as f64 / RUNS as f64).collect()
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn affix_mods(t: &Tab, r: usize) -> Vec<Mod> {
    (1..=3)
        .filter(|i| !t.s(r, &format!("mod{i}code")).is_empty())
        .map(|i| Mod {
            code: t.s(r, &format!("mod{i}code")).into(),
            param: t.s(r, &format!("mod{i}param")).into(),
            min: t.n(r, &format!("mod{i}min")),
            max: t.n(r, &format!("mod{i}max")),
        })
        .collect()
}

fn read_affix(t: &Tab, r: usize, prefix: bool, skills: &HashMap<String, String>) -> Res<Affix> {
    let mods = affix_mods(t, r);
    let name = t.s(r, "Name").to_string();
    let (stats, text) = describe_all(&mods, skills).map_err(|c| format!("affix \"{name}\": unknown stat {c}"))?;
    let list = |k: &str, n: usize| -> Vec<String> {
        (1..=n).map(|i| t.s(r, &format!("{k}{i}")).to_string()).take_while(|s| !s.is_empty()).collect()
    };
    Ok(Affix {
        prefix,
        name,
        level: t.n(r, "level"),
        maxlevel: t.n(r, "maxlevel"),
        levelreq: t.n(r, "levelreq"),
        class_only: t.s(r, "classspecific").into(),
        freq: t.n(r, "frequency"),
        group: t.n(r, "group"),
        itypes: list("itype", 7),
        etypes: list("etype", 5),
        is_sockets: mods[0].code == "sock",
        stats,
        text,
    })
}

fn read_items(t: &HashMap<&str, Tab>) -> HashMap<String, Base> {
    let mut m = HashMap::new();
    for name in ["armor", "weapons", "misc"] {
        let t = &t[name];
        for r in 0..t.len() {
            let code = t.s(r, "code").to_string();
            if code.is_empty() {
                continue;
            }
            let two = (t.n(r, "2handmindam"), t.n(r, "2handmaxdam"));
            let one = (t.n(r, "mindam"), t.n(r, "maxdam"));
            let shown = ITEM_NAMES.iter().find(|n| n.0 == code).map_or(t.s(r, "name"), |n| n.1);
            let is_rune = crate::upgrade::Stone::from_code(&code);
            m.insert(
                code.clone(),
                Base {
                    name: is_rune.map(|s| s.name() + if code.starts_with('r') { " Rune" } else { "" }).unwrap_or_else(|| shown.to_string()),
                    qlvl: t.n(r, "level"),
                    levelreq: t.n(r, "levelreq"),
                    str: t.n(r, "reqstr"),
                    dex: t.n(r, "reqdex"),
                    magic_lvl: t.n(r, "magic lvl"),
                    types: [t.s(r, "type").into(), t.s(r, "type2").into()],
                    tiers: [t.s(r, "normcode").into(), t.s(r, "ubercode").into(), t.s(r, "ultracode").into()],
                    defense: if name == "armor" { (t.n(r, "minac"), t.n(r, "maxac")) } else { (0, 0) },
                    damage: (name == "weapons").then_some(if one.1 > 0 { one } else { two }),
                    sockets: t.n(r, "gemsockets"),
                    spawnable: t.s(r, "spawnable") == "1",
                    quest: t.n(r, "quest") > 0,
                    stash_stack: t.n(r, "AdvancedStashStackable") > 0,
                    code,
                },
            );
        }
    }
    m
}

fn read_types(t: &Tab) -> Types {
    let mut ty = Types::default();
    for r in 0..t.len() {
        let code = t.s(r, "Code").to_string();
        if !code.is_empty() {
            ty.parents.insert(code.clone(), [t.s(r, "Equiv1").into(), t.s(r, "Equiv2").into()]);
            ty.class.insert(code, t.s(r, "Class").into());
        }
    }
    ty
}

/// items.json: item code -> icon file. Without it only runes and gems have icons.
fn read_assets(path: &Path) -> HashMap<String, String> {
    let Some(ljson::V::Arr(list)) = std::fs::read_to_string(path).ok().and_then(|t| ljson::loads(&t).ok()) else {
        return HashMap::new();
    };
    let mut m = HashMap::new();
    for e in list {
        if let ljson::V::Obj(pairs) = e {
            for (code, v) in pairs {
                if let Some(a) = v.get("asset").and_then(|a| a.as_str()) {
                    m.insert(code, a.to_string());
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real tables; None on machines without them (CI).
    fn book() -> Option<Book> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("reference/data");
        let src = Sources { vanilla: root.join("global/excel"), built: None };
        src.vanilla.join("cubemain.txt").is_file().then(|| Book::load(&src, &root.join("hd/items/items.json")).unwrap())
    }
    fn get<'a>(b: &'a Book, name: &str) -> &'a Recipe {
        b.recipes.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no recipe {name}"))
    }
    fn labels(r: &Recipe) -> Vec<&str> {
        r.inputs.iter().map(|i| i.label.as_str()).collect()
    }
    fn fixed(r: &Recipe) -> Vec<&str> {
        r.fixed.iter().map(|l| l.text.as_str()).collect()
    }
    fn fam<'a>(v: &'a [Family], label: &str) -> &'a Family {
        v.iter().find(|f| f.label == label).unwrap_or_else(|| panic!("no family {label}"))
    }

    #[test]
    fn level_rules() {
        for l in 1..=99 {
            assert_eq!(affix_odds(l).iter().sum::<u32>(), 100);
        }
        assert_eq!((affix_odds(30)[0], affix_odds(31)[1], affix_odds(50)[1], affix_odds(51)[2], affix_odds(70)[2], affix_odds(71)[3]), (40, 60, 60, 80, 80, 100));
        let b = |qlvl, magic_lvl| Base { qlvl, magic_lvl, ..Default::default() };
        // Battle.net's and Maxroll's example: character 78, item 85, base quality level 86
        assert_eq!(affix_level(78 * 50 / 100 + 85 * 50 / 100, &b(86, 0)), 73);
        assert_eq!(affix_level(87, &b(1, 0)), 87); // rings, amulets
        assert_eq!(affix_level(80, &b(24, 3)), 83); // circlet
        assert_eq!(affix_level(99, &b(85, 18)), 99);
        assert_eq!(level_for(90, &b(1, 0)), Some(90));
        // the Diablo Wiki's example: highest affix 73, four affixes
        assert_eq!(wear_level(73, 4, &b(1, 0)), 95);
        assert_eq!(wear_level(90, 4, &b(1, 0)), 98);
    }

    #[test]
    fn texts() {
        let sk = HashMap::from([("44".to_string(), "Frost Nova".to_string())]);
        let t = |code: &str, param: &str, min, max| describe(&Mod { code: code.into(), param: param.into(), min, max }, &sk).map(|x| x.1);
        assert_eq!(t("gethit-skill", "44", 5, 4).unwrap(), "5% Chance to Cast Level 4 Frost Nova when Struck");
        assert_eq!(t("cast1", "", 5, 10).unwrap(), "+5 to 10% Faster Cast Rate");
        assert_eq!(t("howl", "", 32, 32).unwrap(), "Hit Makes Monsters Flee 25%");
        assert_eq!(t("dmg-pois", "50", 31, 31).unwrap(), "+6 Poison Damage over 2 Seconds");
        assert_eq!(t("mana/lvl", "6", 0, 0).unwrap(), "+0.75 Mana per character level");
        assert_eq!(t("nonsense", "", 0, 0), None);
    }

    #[test]
    fn chances_follow_the_rules() {
        let a = |prefix, group, freq| Affix {
            prefix, group, freq, name: String::new(), level: 1, maxlevel: 0, levelreq: 1, class_only: String::new(),
            itypes: vec![], etypes: vec![], is_sockets: false, stats: vec![], text: String::new(),
        };
        // one group per side: with 4 affixes each side is hit unless all tosses go the other way
        let v = [a(true, 1, 300), a(true, 1, 100), a(false, 2, 1)];
        let c = chances(&v.iter().collect::<Vec<_>>(), &|_| true, false, [0, 0, 0, 100]);
        assert!((c[0] + c[1] - 15.0 / 16.0).abs() < 0.02, "{c:?}");
        assert!((c[0] / c[1] - 3.0).abs() < 0.2, "{c:?}");
        // five groups on one side only: at most 3 of them
        let v: Vec<_> = (0..5).map(|g| a(true, g, 1)).collect();
        let c = chances(&v.iter().collect::<Vec<_>>(), &|_| true, false, [0, 0, 0, 100]);
        assert!(c.iter().sum::<f64>() <= 3.0);
    }

    #[test]
    fn every_enabled_recipe_is_there() {
        let Some(b) = book() else { return };
        // counted here straight from the file
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("reference/data/global/excel/cubemain.txt");
        let rows = table::read_table(&p).unwrap();
        let h = table::header(&rows);
        let on: Vec<_> = rows[1..].iter().filter(|r| r[h["enabled"]] == "1").collect();
        let left_out = on.iter().filter(|r| {
            let o = r[h["output"]].trim_matches('"').split(',').next().unwrap();
            SKIPPED.contains(&o) || crate::upgrade::Stone::from_code(o).is_some()
        }).count();
        assert_eq!(b.recipes.len() + left_out, on.len());
        let crafts: Vec<_> = b.recipes.iter().filter(|r| r.crafted).collect();
        assert_eq!(crafts.len(), 36);
        assert_eq!(on.iter().filter(|r| r[h["output"]].contains("crf")).count(), 36);
        // same number of things as the cube needs (sockets and rares: numinputs counts each)
        let mut names = HashSet::new();
        for r in &b.recipes {
            assert!(names.insert(&r.name), "two recipes are called {}", r.name);
            assert!(!r.inputs.is_empty() && r.inputs.iter().all(|i| !i.label.is_empty()), "{}", r.name);
        }
        let mut want: Vec<i64> = on.iter().map(|r| r[h["numinputs"]].parse().unwrap()).collect();
        let mut got: Vec<i64> = b.recipes.iter().map(|r| r.inputs.iter().map(|i| i.qty as i64).sum()).collect();
        want.sort();
        got.sort();
        for n in got {
            let i = want.iter().position(|w| *w == n).unwrap_or_else(|| panic!("no recipe with {n} ingredients left"));
            want.remove(i);
        }
        for r in crafts {
            assert_eq!(r.inputs.len(), 4, "{}", r.name);
            assert_eq!(r.inputs[1].label, "Jewel", "{}", r.name);
            assert!(r.inputs[2].label.ends_with(" Rune") && r.inputs[3].label.starts_with("Perfect "), "{}", r.name);
            assert_eq!((r.plvl, r.ilvl, r.lvl), (50, 50, 0));
            assert!(r.fixed.len() >= 3 && !r.bases().is_empty());
            for c in r.bases() {
                assert!(!b.families(b.base(c).unwrap(), 80).is_empty(), "{} {c}", r.name);
            }
        }
    }

    /// Ingredients, bases and fixed stats as on https://maxroll.gg/d2/items/crafted-items
    #[test]
    fn three_crafts_by_hand() {
        let Some(b) = book() else { return };
        let r = get(&b, "Caster Amulet");
        assert_eq!(labels(r), ["Magic Amulet", "Jewel", "Ral Rune", "Perfect Amethyst"]);
        assert_eq!(fixed(r), ["Regenerate Mana 4 to 10%", "+10 to 20 Mana", "+5 to 10% Faster Cast Rate"]);
        let amu = b.base("amu").unwrap();
        let f = b.families(amu, 90);
        // +2 to a class needs affix level 90, so character 95 + item 85 is just enough... and 89 is not
        let all = fam(&f, "All Skills of a Class");
        assert_eq!(all.tiers.iter().filter(|t| t.text.starts_with("+2") && t.when == When::Now).count(), 8);
        let f = b.families(amu, 89);
        assert!(fam(&f, "All Skills of a Class").tiers.iter().filter(|t| t.text.starts_with("+2")).all(|t| t.when == When::Later(90)));
        assert!((f.iter().map(|x| x.chance).sum::<f64>() - 4.0).abs() < 0.05); // always 4 random affixes
        // "of the Apprentice" on top of the fixed 5-10% is how these reach 20%
        assert_eq!(fam(&f, "Faster Cast Rate").best().unwrap().text, "+10% Faster Cast Rate");
        assert!(f.iter().all(|x| x.label != "Increased Attack Speed" && x.label != "Faster Run/Walk"));

        let r = get(&b, "Blood Gloves");
        assert_eq!(labels(r), ["Magic Heavy Gloves", "Jewel", "Nef Rune", "Perfect Ruby"]);
        let names = |r: &Recipe| r.bases().iter().map(|c| b.base(c).unwrap().name.clone()).collect::<Vec<_>>();
        assert_eq!(names(r), ["Heavy Gloves", "Sharkskin Gloves", "Vampirebone Gloves"]);
        assert_eq!(fixed(r), ["1 to 3% Life Stolen per Hit", "+10 to 20 Life", "5 to 10% Chance of Crushing Blow"]);
        let f = b.families(b.base("uvg").unwrap(), 85);
        assert_eq!(fam(&f, "Increased Attack Speed").best().unwrap().text, "+20% Increased Attack Speed");
        assert!(fam(&f, "Skills of one Tree").tiers.iter().any(|t| t.text == "+2 to Javelin and Spear Skills (Amazon)"));

        let r = get(&b, "Hit Power Gloves");
        assert_eq!(labels(r), ["Magic Chain Gloves", "Jewel", "Ort Rune", "Perfect Sapphire"]);
        assert_eq!(names(r), ["Chain Gloves", "Heavy Bracers", "Vambraces"]);
        assert_eq!(fixed(r), ["5% Chance to Cast Level 4 Frost Nova when Struck", "Attacker Takes 3 to 7 Damage", "Knockback"]);
    }

    #[test]
    fn stash_check() {
        let Some(b) = book() else { return };
        let r = get(&b, "Caster Amulet");
        let st = |v: &[(&str, u32)]| v.iter().map(|(c, n)| (c.to_string(), *n)).collect::<BTreeMap<_, _>>();
        assert_eq!(have(r, &st(&[("r08", 3)])), [None, None, Some((3, 1)), Some((0, 1))]);
        assert!(!can_make(r, &st(&[("r08", 3)])));
        assert!(can_make(r, &st(&[("r08", 1), ("gpv", 1)])));
        let r = get(&b, "Re-roll a magic item");
        assert!(can_make(r, &st(&[("gpv", 1), ("gpr", 2)])));
        assert!(!can_make(r, &st(&[("gpv", 1), ("glr", 2)])));
        assert!(!can_make(get(&b, "Magic Amulet (from 3 magic rings)"), &st(&[("r08", 9)])));
    }

    /// Prints the whole book: `cargo test print_book -- --nocapture --ignored`
    #[test]
    #[ignore]
    fn print_book() {
        let b = book().unwrap();
        for r in &b.recipes {
            println!("\n[{:?}] {}  icon {:?}  {}", r.section, r.name, r.icon, r.level_rule().unwrap_or_default());
            for i in &r.inputs {
                println!("   {}x {} ({}) icon {:?} codes {} bases {}", i.qty, i.label, i.sub, i.icon, i.codes.len(), i.bases.len());
            }
            for l in &r.fixed {
                println!("   = {}", l.text);
            }
            for n in &r.notes {
                println!("   * {n}");
            }
        }
        for (code, l) in [("amu", 87), ("uvg", 85), ("wnd", 85)] {
            println!("\n--- {code} craft level {l}, affix level {}", affix_level(l, b.base(code).unwrap()));
            for f in b.families(b.base(code).unwrap(), l) {
                println!("{} {:<28} {:>5.1}%  best {:?}  next {:?}  ({} sizes)", if f.prefix { "pre" } else { "suf" }, f.label, f.chance * 100.0, f.best().map(|t| &t.text), f.next().map(|(t, l)| (&t.text, l)), f.tiers.len());
            }
        }
        println!("{:?}", b.all_stats());
    }
}
