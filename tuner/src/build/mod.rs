//! The mod build, ported from build.py so the tuner needs no Python.
//! Output is byte-for-byte what `python build.py` writes (checked with `--parity`).

mod bosses;
pub mod ljson;
mod loot;
pub mod perfect;
mod runes;
pub mod small;
pub mod stash;
pub mod table;
mod tccalc;
pub mod parity;
pub mod uniques;

use loot::{LootParams, Num};
use std::path::{Path, PathBuf};
use table::*;
use toml_edit::{DocumentMut, Item};

const TABLE_SETS: [&str; 2] = ["", "base"];
const MANAGED: [&str; 19] = [
    "treasureclassex", "monstats", "hireling", "uniqueitems", "itemratio", "skills", "states",
    "setitems", "magicprefix", "magicsuffix", "automagic", "qualityitems", "runes", "cubemain",
    "propertygroups", "weapons", "armor", "misc", "inventory",
];

pub type Log<'a> = &'a mut dyn FnMut(&str);

#[derive(Clone, Copy, Default)]
pub struct Opts {
    pub dry_run: bool,
    pub no_check: bool,
}

// ------------------------------------------------------------- settings
fn section<'a>(doc: &'a DocumentMut, name: &str) -> Option<&'a Item> {
    doc.get(name)
}
fn get<'a>(s: Option<&'a Item>, key: &str) -> Option<&'a Item> {
    s.and_then(|t| t.get(key))
}
fn truthy(i: Option<&Item>, default: bool) -> bool {
    match i {
        None => default,
        Some(i) => {
            if let Some(b) = i.as_bool() {
                b
            } else if let Some(n) = i.as_integer() {
                n != 0
            } else if let Some(f) = i.as_float() {
                f != 0.0
            } else if let Some(s) = i.as_str() {
                !s.is_empty()
            } else if let Some(a) = i.as_array() {
                !a.is_empty()
            } else {
                true
            }
        }
    }
}
fn as_num(i: Option<&Item>, default: Num) -> Num {
    match i {
        None => default,
        Some(i) => {
            if let Some(n) = i.as_integer() {
                Num::I(n)
            } else if let Some(f) = i.as_float() {
                Num::F(f)
            } else if let Some(b) = i.as_bool() {
                Num::I(b as i64)
            } else {
                default
            }
        }
    }
}
/// Python int(): floats truncate.
fn as_int(i: Option<&Item>, default: i64) -> i64 {
    match as_num(i, Num::I(default)) {
        Num::I(n) => n,
        Num::F(f) => f.trunc() as i64,
    }
}
fn as_f64(i: Option<&Item>, default: f64) -> f64 {
    as_num(i, Num::F(default)).f()
}
fn as_str(i: Option<&Item>, default: &str) -> String {
    i.and_then(|i| i.as_str()).unwrap_or(default).to_string()
}
fn str_list(i: Option<&Item>) -> Vec<String> {
    i.and_then(|i| i.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn rune_params(s: Option<&Item>) -> Res<runes::RuneParams> {
    let p = as_str(get(s, "preset"), "sp");
    let (q, mult) = if p == "custom" {
        (as_f64(get(s, "curve_q"), 1.12), as_int(get(s, "rune_mult"), 12))
    } else if let Some(x) = runes::preset(&p) {
        x
    } else {
        return Err(format!("settings: unknown runes.preset '{p}' (mild | sp | generous | custom)"));
    };
    Ok(runes::RuneParams {
        q,
        rune_mult: mult,
        countess_floor: truthy(get(s, "countess_vanilla_floor"), true),
        countess_bonus_picks: as_int(get(s, "countess_bonus_rolls"), 1),
    })
}

fn loot_params(s: Option<&Item>) -> Res<LootParams> {
    let p = as_str(get(s, "preset"), "sp");
    if p == "custom" {
        let mut b = loot::preset("sp").unwrap();
        b.uber_keys_mult = as_num(get(s, "uber_keys_mult"), b.uber_keys_mult);
        b.ancient_statue_mult = as_num(get(s, "ancient_statue_mult"), b.ancient_statue_mult);
        b.sunder_mult = as_num(get(s, "sunder_mult"), b.sunder_mult);
        b.sunder_even_types = truthy(get(s, "sunder_even_types"), b.sunder_even_types);
        b.essence_mult = as_num(get(s, "essence_mult"), b.essence_mult);
        b.jewelry_mult = as_num(get(s, "jewelry_mult"), b.jewelry_mult);
        b.jewelry_unique_mod = as_num(get(s, "jewelry_unique_mod"), b.jewelry_unique_mod);
        b.jewelry_set_mod = as_num(get(s, "jewelry_set_mod"), b.jewelry_set_mod);
        b.chase_jewelry_rarity = truthy(get(s, "chase_jewelry_rarity"), b.chase_jewelry_rarity);
        return Ok(b);
    }
    loot::preset(&p).ok_or_else(|| format!("settings: unknown loot.preset '{p}' (mild | sp | generous | custom)"))
}

fn uniques_params(s: Option<&Item>) -> Res<uniques::UniqueParams> {
    let p = as_str(get(s, "preset"), "sp");
    let (hours, label) = if p == "custom" {
        let h = as_f64(get(s, "hours_per_item"), 25.0);
        (h, py_float(h))
    } else if let Some(h) = uniques::preset_hours(&p) {
        (h as f64, h.to_string())
    } else {
        return Err(format!("settings: unknown uniques.preset '{p}' (mild | sp | generous | custom)"));
    };
    let mut items = str_list(get(s, "items"));
    if items.is_empty() {
        items = uniques::CHASE.iter().map(|(n, _)| n.to_string()).collect();
    }
    let exclude = str_list(get(s, "exclude"));
    items.retain(|n| !exclude.contains(n));
    items.extend(str_list(get(s, "extra")));
    Ok(uniques::UniqueParams { hours_per_item: hours, hours_label: label, items })
}

fn perfect_params(s: Option<&Item>) -> Res<perfect::PerfectParams> {
    let tiers = match get(s, "affix_tiers") {
        None => "perfect".to_string(),
        Some(i) => py_str(i),
    }
    .to_lowercase();
    if !perfect::TIERS.contains(&tiers.as_str()) {
        return Err(format!("settings: perfect.affix_tiers must be perfect | equal | normal, not '{tiers}'"));
    }
    Ok(perfect::PerfectParams { switches: perfect::SWITCHES.map(|k| truthy(get(s, k), true)), affix_tiers: tiers })
}

fn item_level_params(s: Option<&Item>) -> small::ItemLevelParams {
    small::ITEM_LEVEL_SWITCHES.map(|k| truthy(get(s, k), true))
}

fn stash_params(s: Option<&Item>) -> Res<String> {
    let tabs = match get(s, "advanced_tabs") {
        None => "merge".to_string(),
        Some(i) => py_str(i),
    }
    .to_lowercase();
    if !stash::TAB_MODES.contains(&tabs.as_str()) {
        return Err(format!("settings: stash.advanced_tabs must be keep | merge, not '{tabs}'"));
    }
    Ok(tabs)
}

/// Python str() of a scalar settings value (enough for error messages).
fn py_str(i: &Item) -> String {
    if let Some(s) = i.as_str() {
        s.to_string()
    } else if let Some(b) = i.as_bool() {
        if b { "True".into() } else { "False".into() }
    } else if let Some(n) = i.as_integer() {
        n.to_string()
    } else if let Some(f) = i.as_float() {
        py_float(f)
    } else {
        i.to_string().trim().to_string()
    }
}

/// Python's repr of a float, enough for log lines.
fn py_float(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e16 { format!("{x:.1}") } else { format!("{x}") }
}

/// `{:g}` like Python's format(x, 'g') for the values we print.
fn g(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

struct Ctx {
    root: PathBuf,
    doc: DocumentMut,
    excel: PathBuf,
    game_dir: PathBuf,
    name: String,
}

fn load(root: &Path, settings: &Path) -> Res<Ctx> {
    let text = std::fs::read_to_string(settings).map_err(|e| format!("can't read {}: {e}", settings.display()))?;
    let doc: DocumentMut = text.parse().map_err(|e| format!("{} is not valid TOML: {e}", settings.display()))?;
    let excel = root.join(as_str(doc.get("vanilla_excel"), "reference/data/global/excel"));
    if !excel.join("treasureclassex.txt").is_file() {
        return Err(format!("no vanilla tables in {}; extract them first (see README)", excel.display()));
    }
    let game_dir = PathBuf::from(doc.get("game_dir").and_then(|i| i.as_str()).ok_or("settings: game_dir is missing")?);
    let name = as_str(doc.get("mod_name"), "SPTuned");
    Ok(Ctx { root: root.to_path_buf(), doc, excel, game_dir, name })
}

fn extracted_version(excel: &Path) -> Option<String> {
    let mut d = std::path::absolute(excel).unwrap_or(excel.to_path_buf());
    for _ in 0..5 {
        if let Some(v) = read_version(&d) {
            return Some(v);
        }
        d = d.parent()?.to_path_buf();
    }
    None
}

fn version_status(game: &Option<String>, tables: &Option<String>, label: &str) -> (bool, String) {
    let Some(game) = game else {
        return (false, format!("installed game version unknown (no .build.info in game_dir); can't check the {label}"));
    };
    let Some(tables) = tables else {
        return (
            false,
            format!("{label}: game version not recorded. Re-extract with tools/casc_extract.py (it now records the version), then rebuild."),
        );
    };
    if tables != game {
        return (
            false,
            format!(
                "{label} come from game {tables}, but the installed game is {game}. Re-extract with tools/casc_extract.py, then build the mod again, or the mod's old tables hide new items, monsters and fixes from the patch."
            ),
        );
    }
    (true, format!("{label} match the installed game ({game})"))
}

/// build.py --check: (all current?, lines starting "OK   " / "OLD  ").
pub fn check(root: &Path, settings: &Path) -> Res<(bool, Vec<String>)> {
    let c = load(root, settings)?;
    let mod_dir = c.game_dir.join("mods").join(&c.name);
    let game_v = game_version(&c.game_dir);
    let (ok_ref, line_ref) = version_status(&game_v, &extracted_version(&c.excel), "extracted tables");
    let (mut ok_mod, mut line_mod) = version_status(&game_v, &read_version(&mod_dir), "built mod tables");
    if !mod_dir.is_dir() {
        ok_mod = false;
        line_mod = format!("no mod built yet in {}", mod_dir.display());
    }
    let tag = |ok: bool| if ok { "OK   " } else { "OLD  " };
    Ok((ok_ref && ok_mod, vec![format!("{}{line_ref}", tag(ok_ref)), format!("{}{line_mod}", tag(ok_mod))]))
}

/// build.py: builds the mod from `settings` into <game_dir>/mods/<mod_name>.
pub fn run(root: &Path, settings: &Path, opts: Opts, log: Log) -> Res<()> {
    let c = load(root, settings)?;
    let mpq = c.game_dir.join("mods").join(&c.name).join(format!("{}.mpq", c.name));
    let mod_dir = mpq.parent().unwrap().to_path_buf();
    let game_v = game_version(&c.game_dir);
    let ref_v = extracted_version(&c.excel);
    let (ok_ref, line_ref) = version_status(&game_v, &ref_v, "extracted tables");
    if ok_ref {
        log(&line_ref);
    } else {
        let bar = "!".repeat(78);
        log(&bar);
        log(&format!("WARNING: {line_ref}"));
        log(&bar);
    }
    let d = &c.doc;
    let (rs, ls, us, bs, ms, fs) =
        (section(d, "runes"), section(d, "loot"), section(d, "uniques"), section(d, "bosses"), section(d, "mercs"), section(d, "base_mf"));
    let (ps, is) = (section(d, "perfect"), section(d, "item_level"));
    let (ss, cs) = (section(d, "stash"), section(d, "cube"));
    let mut on = [
        ("runes", truthy(get(rs, "enabled"), false)),
        ("loot", truthy(get(ls, "enabled"), false)),
        ("uniques", truthy(get(us, "enabled"), false)),
        ("bosses", truthy(get(bs, "enabled"), false)),
        ("mercs", truthy(get(ms, "enabled"), false)),
        ("base_mf", truthy(get(fs, "enabled"), false)),
        ("perfect", truthy(get(ps, "enabled"), false)),
        ("item_level", truthy(get(is, "enabled"), false)),
        ("stash", truthy(get(ss, "enabled"), false)),
        ("cube", truthy(get(cs, "enabled"), false)),
    ];
    let mf = as_int(get(fs, "magic_find"), 100);
    let mf_mode = as_str(get(fs, "mode"), "additive").to_lowercase();
    if mf_mode != "additive" && mf_mode != "table" {
        return Err(format!("base_mf mode must be \"additive\" or \"table\", not '{mf_mode}'"));
    }
    if on[5].1 && mf <= 0 {
        on[5].1 = false;
    }
    let is_on = |k: &str| on.iter().any(|(n, v)| *n == k && *v);
    log(&format!(
        "parts: {}",
        on.iter().map(|(k, v)| format!("{k} {}", if *v { "ON" } else { "off" })).collect::<Vec<_>>().join(", ")
    ));
    let rp = if is_on("runes") { Some(rune_params(rs)?) } else { None };
    if let Some(p) = &rp {
        log(&format!(
            "  runes: preset {} (q={}, rune_mult={}, countess floor {})",
            as_str(get(rs, "preset"), "sp"),
            g(p.q),
            p.rune_mult,
            if p.countess_floor { "on" } else { "off" }
        ));
    }
    let lp = if is_on("loot") { Some(loot_params(ls)?) } else { None };
    if let Some(p) = &lp {
        log(&format!("  loot: preset {} ({})", as_str(get(ls, "preset"), "sp"), p.describe()));
    }
    let up = if is_on("uniques") { Some(uniques_params(us)?) } else { None };
    if let Some(p) = &up {
        log(&format!(
            "  uniques: preset {} (~1 per {} h each, {} uniques)",
            as_str(get(us, "preset"), "sp"),
            g(p.hours_per_item),
            p.items.len()
        ));
    }
    let pp = if is_on("perfect") { Some(perfect_params(ps)?) } else { None };
    if let Some(p) = &pp {
        let sw: Vec<&str> = perfect::SWITCHES.iter().copied().filter(|k| p.on(k)).collect();
        log(&format!("  perfect: affix tiers {}, {}", p.affix_tiers, sw.join(", ")));
    }
    let ip = if is_on("item_level") { Some(item_level_params(is)) } else { None };
    if let Some(p) = &ip {
        let sw: Vec<&str> = small::ITEM_LEVEL_SWITCHES.iter().zip(p).filter(|(_, on)| **on).map(|(k, _)| *k).collect();
        log(&format!("  item level: {}", sw.join(", ")));
    }
    let tabs = stash_params(ss)?;
    let (stash_on, cube_on) = (is_on("stash"), is_on("cube"));
    if stash_on {
        log(&format!("  stash: {}x{} tabs, advanced tabs {tabs}", stash::STASH_GRID.0, stash::STASH_GRID.1));
    }
    if cube_on {
        log(&format!("  cube: {}x4", stash::CUBE_GRID_X));
    }
    if (stash_on || cube_on) && as_str(c.doc.get("savepath"), "../") == "../" {
        log("  WARNING: stash/cube use your normal saves (savepath \"../\"). Items in the extra space can be lost if those characters are opened without this part (vanilla game, or the part switched off). Empty the extra space first, or use savepath \"SPTuned/\".");
    }

    for sub in TABLE_SETS {
        let src = if sub.is_empty() { c.excel.clone() } else { c.excel.join(sub) };
        if !src.join("treasureclassex.txt").is_file() {
            continue;
        }
        let mut out: Vec<(&str, Table)> = Vec::new();
        let tc_v = read_table(&src.join("treasureclassex.txt"))?;
        let mut tc = tc_v.clone();
        if let Some(p) = &rp {
            tc = runes::apply(&tc_v, p)?;
        }
        if let Some(p) = &lp {
            let mut un = read_table(&src.join("uniqueitems.txt"))?;
            let l = loot::apply(&mut tc, &mut un, p)?;
            let reduced = l.iter().filter(|x| x.contains("reduced") && !x.contains("Pandemonium Key")).count();
            log(&format!(
                "  excel/{sub}: loot -> {} table changes{}",
                l.len(),
                if reduced > 0 { format!(" ({reduced} tables without NoDrop lose a little of their other drops)") } else { String::new() }
            ));
            if p.chase_jewelry_rarity {
                out.push(("uniqueitems", un));
            }
        }
        if let Some(p) = &up {
            let un_u = read_table(&src.join("uniqueitems.txt"))?;
            let ms_u = read_table(&src.join("monstats.txt"))?;
            let lairs = uniques::superunique_levels(&src);
            for line in uniques::apply(&mut tc, &un_u, p, &ms_u, &lairs)? {
                log(&format!("  excel/{sub}: uniques {line}"));
            }
        }
        if (rp.is_some() || lp.is_some() || up.is_some()) && !opts.no_check {
            let fails = runes::floor_check(&tc_v, &tc)?;
            log(&format!(
                "  excel/{sub}: rune floor check {}",
                if fails == 0 { "OK (no rune rarer than vanilla)".to_string() } else { format!("{fails} runes rarer than vanilla") }
            ));
        }
        if is_on("bosses") {
            let mut msr = read_table(&src.join("monstats.txt"))?;
            let l = bosses::apply(&mut msr, &mut tc, truthy(get(bs, "keep_ancient_statues"), true))?;
            log(&format!("  excel/{sub}: bosses -> {} boss/difficulty entries now use quest drops", l.len()));
            out.push(("monstats", msr));
        }
        if rp.is_some() || lp.is_some() || up.is_some() || is_on("bosses") {
            out.push(("treasureclassex", tc));
        }
        if is_on("mercs") {
            let mut hl = read_table(&src.join("hireling.txt"))?;
            for line in small::mercs(&mut hl, as_f64(get(ms, "revive_cost_fraction"), 0.2))? {
                log(&format!("  excel/{sub}: mercs {line}"));
            }
            out.push(("hireling", hl));
        }
        if is_on("base_mf") && mf_mode == "additive" {
            let mut sk = read_table(&src.join("skills.txt"))?;
            let mut st = read_table(&src.join("states.txt"))?;
            let l = small::additive(&mut sk, &mut st, mf)?;
            log(&format!("  excel/{sub}: base MF {mf}% (additive) -> {}", l.join("; ")));
            out.push(("skills", sk));
            out.push(("states", st));
        } else if is_on("base_mf") {
            let mut ir = read_table(&src.join("itemratio.txt"))?;
            let l = small::table_mode(&mut ir, mf)?;
            log(&format!("  excel/{sub}: base MF {mf}% (table) -> {}", l.join("; ")));
            out.push(("itemratio", ir));
        }

        if let Some(p) = &pp {
            // tables an earlier part already changed (loot's uniqueitems) are built on
            let mut pt: Vec<(&str, Table)> = Vec::new();
            for t in perfect::needed(p) {
                let rows = match out.iter().position(|(n, _)| *n == t) {
                    Some(i) => out.remove(i).1,
                    None => read_table(&src.join(format!("{t}.txt")))?,
                };
                pt.push((t, rows));
            }
            for line in perfect::apply(&mut pt, p)? {
                log(&format!("  excel/{sub}: perfect {line}"));
            }
            out.extend(pt);
        }
        if let Some(p) = &ip {
            let mut it: Vec<(&str, Table)> = Vec::new();
            for t in small::item_level_needed(p) {
                it.push((t, read_table(&src.join(format!("{t}.txt")))?));
            }
            for line in small::item_level(&mut it, p)? {
                log(&format!("  excel/{sub}: item level {line}"));
            }
            for (t, rows) in it {
                out.retain(|(n, _)| *n != t);
                out.push((t, rows));
            }
        }
        if stash_on || cube_on {
            let mut inv = read_table(&src.join("inventory.txt"))?;
            let l = stash::apply_inventory(&mut inv, stash_on, cube_on)?;
            log(&format!("  excel/{sub}: stash/cube -> {} grids bigger", l.len()));
            out.push(("inventory", inv));
        }

        if opts.dry_run {
            continue;
        }
        let mut dest = mpq.join("data").join("global").join("excel");
        if !sub.is_empty() {
            dest = dest.join(sub);
        }
        for t in MANAGED {
            let path = dest.join(format!("{t}.txt"));
            if let Some((_, rows)) = out.iter().find(|(n, _)| *n == t) {
                write_table(rows, &path)?;
            } else {
                for ext in [".txt", ".bin"] {
                    let stale = dest.join(format!("{t}{ext}"));
                    if stale.exists() {
                        std::fs::remove_file(&stale).map_err(|e| format!("can't remove {}: {e}", stale.display()))?;
                        log(&format!("  removed {}", stale.display()));
                    }
                }
            }
        }
    }

    let data_root = std::path::absolute(&c.excel).unwrap_or(c.excel.clone());
    let data_root = data_root.parent().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
    let mut ui: Vec<(String, Vec<u8>)> = Vec::new();
    if stash_on || cube_on {
        for (k, v) in stash::layouts(&data_root, stash_on, &tabs, cube_on)? {
            ui.push((format!("global/ui/layouts/{k}"), v));
        }
        let assets = c.root.join("assets").join("olegbl");
        for (k, v) in stash::sprites(&assets, &data_root, stash_on, &tabs, cube_on)? {
            ui.push((format!("hd/{k}"), v));
        }
        log(&format!(
            "  ui: {} layouts, {} sprites",
            ui.iter().filter(|(k, _)| k.ends_with(".json")).count(),
            ui.iter().filter(|(k, _)| k.ends_with(".sprite")).count()
        ));
    }
    if opts.dry_run {
        log("dry run: nothing written");
        return Ok(());
    }
    let managed_ui: Vec<String> = stash::managed_layouts()
        .iter()
        .map(|k| format!("global/ui/layouts/{k}"))
        .chain(stash::managed_sprites().iter().map(|k| format!("hd/{k}")))
        .collect();
    for k in &managed_ui {
        let path = k.split('/').fold(mpq.join("data"), |p, s| p.join(s));
        if let Some((_, v)) = ui.iter().find(|(n, _)| n == k) {
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("can't create {}: {e}", d.display()))?;
            }
            std::fs::write(&path, v).map_err(|e| format!("can't write {}: {e}", path.display()))?;
        } else if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("can't remove {}: {e}", path.display()))?;
            log(&format!("  removed {}", path.display()));
        }
    }
    write_modinfo(&mpq, &c.name, &as_str(c.doc.get("savepath"), "../"))?;
    let dvb = c.root.join("reference").join("data").join("global").join("dataversionbuild.txt");
    if dvb.is_file() {
        let dest = mpq.join("data").join("global").join("dataversionbuild.txt");
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&dvb, &dest).map_err(|e| format!("can't copy dataversionbuild.txt: {e}"))?;
    } else {
        log("WARNING: reference/data/global/dataversionbuild.txt missing; the game will show a data version warning. Extract it with --filter dataversionbuild.");
    }
    if let Some(v) = &ref_v {
        write_version(&mod_dir, v)?;
    }
    log(&format!("mod written to {}", mod_dir.display()));
    log(&format!("launch with: -mod {} -txt", c.name));
    Ok(())
}

/// Where the built mod lives, for "Open mod folder".
pub fn mod_dir(settings: &Path) -> Option<PathBuf> {
    let doc: DocumentMut = std::fs::read_to_string(settings).ok()?.parse().ok()?;
    let game = doc.get("game_dir")?.as_str()?;
    Some(PathBuf::from(game).join("mods").join(as_str(doc.get("mod_name"), "SPTuned")))
}
