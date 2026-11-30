//! `sptuned-tuner --parity`: builds the mod with this Rust port and with `python build.py`
//! for several setting variants and checks the output files are byte-for-byte equal.

use super::Opts;
use std::path::{Path, PathBuf};
use std::process::Command;
use toml_edit::{value, Array, DocumentMut};

type Edit = fn(&mut DocumentMut);

fn set(d: &mut DocumentMut, s: &str, k: &str, v: toml_edit::Item) {
    d[s][k] = v;
}

fn all(d: &mut DocumentMut, on: bool) {
    for s in ["runes", "loot", "uniques", "bosses", "mercs", "base_mf", "perfect", "item_level", "stash", "cube"] {
        set(d, s, "enabled", value(on));
    }
}

const VARIANTS: &[(&str, Edit)] = &[
    ("current settings.toml", |_| {}),
    ("all sp", |d| {
        all(d, true);
        for s in ["runes", "loot", "uniques"] {
            set(d, s, "preset", value("sp"));
        }
        set(d, "perfect", "affix_tiers", value("perfect"));
        for k in ["unique", "set", "magic_rare", "superior", "runeword", "crafted", "auto_affixes", "property_groups"] {
            set(d, "perfect", k, value(true));
        }
        for k in ["weapons", "armor", "jewelry", "charms", "jewels"] {
            set(d, "item_level", k, value(true));
        }
    }),
    ("all mild, MF 50, mercs 0.5", |d| {
        all(d, true);
        for s in ["runes", "loot", "uniques"] {
            set(d, s, "preset", value("mild"));
        }
        set(d, "base_mf", "magic_find", value(50));
        set(d, "mercs", "revive_cost_fraction", value(0.5));
    }),
    ("all generous, MF table 200, no statues", |d| {
        all(d, true);
        for s in ["runes", "loot", "uniques"] {
            set(d, s, "preset", value("generous"));
        }
        set(d, "base_mf", "mode", value("table"));
        set(d, "base_mf", "magic_find", value(200));
        set(d, "bosses", "keep_ancient_statues", value(false));
    }),
    ("custom everything", |d| {
        all(d, true);
        for s in ["runes", "loot", "uniques"] {
            set(d, s, "preset", value("custom"));
        }
        set(d, "runes", "rune_mult", value(20));
        set(d, "runes", "curve_q", value(1.05));
        set(d, "runes", "countess_vanilla_floor", value(false));
        set(d, "loot", "uber_keys_mult", value(3));
        set(d, "loot", "ancient_statue_mult", value(7));
        set(d, "loot", "sunder_mult", value(5));
        set(d, "loot", "sunder_even_types", value(false));
        set(d, "loot", "essence_mult", value(4));
        set(d, "loot", "jewelry_mult", value(5));
        set(d, "loot", "jewelry_unique_mod", value(512));
        set(d, "loot", "jewelry_set_mod", value(0));
        set(d, "loot", "chase_jewelry_rarity", value(false));
        set(d, "uniques", "hours_per_item", value(7));
        let mut ex = Array::new();
        ex.push("Stormlash");
        ex.push("Titan's Revenge");
        set(d, "uniques", "exclude", value(ex));
        let mut extra = Array::new();
        extra.push("Giantskull");
        extra.push("No Such Unique");
        set(d, "uniques", "extra", value(extra));
        set(d, "mercs", "revive_cost_fraction", value(0.33));
        set(d, "base_mf", "magic_find", value(137));
    }),
    ("countess 3 bonus rolls, MF table 75", |d| {
        all(d, true);
        set(d, "runes", "preset", value("sp"));
        set(d, "runes", "countess_vanilla_floor", value(true));
        set(d, "runes", "countess_bonus_rolls", value(3));
        set(d, "base_mf", "mode", value("table"));
        set(d, "base_mf", "magic_find", value(75));
    }),
    ("QoL only", |d| {
        all(d, false);
        set(d, "mercs", "enabled", value(true));
        set(d, "base_mf", "enabled", value(true));
        set(d, "item_level", "enabled", value(true));
    }),
    ("perfect, equal affix tiers", |d| {
        all(d, false);
        set(d, "perfect", "enabled", value(true));
        set(d, "perfect", "affix_tiers", value("equal"));
        for k in ["unique", "set", "magic_rare", "superior", "runeword", "crafted", "auto_affixes", "property_groups"] {
            set(d, "perfect", k, value(true));
        }
    }),
    ("perfect, normal tiers, no unique/crafted", |d| {
        all(d, false);
        set(d, "perfect", "enabled", value(true));
        set(d, "perfect", "affix_tiers", value("Normal"));
        for k in ["set", "magic_rare", "superior", "runeword", "auto_affixes", "property_groups"] {
            set(d, "perfect", k, value(true));
        }
        set(d, "perfect", "unique", value(false));
        set(d, "perfect", "crafted", value(false));
    }),
    ("item level jewelry + charms only", |d| {
        all(d, false);
        set(d, "item_level", "enabled", value(true));
        for k in ["weapons", "armor", "jewels"] {
            set(d, "item_level", k, value(false));
        }
        set(d, "item_level", "jewelry", value(true));
        set(d, "item_level", "charms", value(true));
    }),
    ("chase jewelry + perfect uniques", |d| {
        all(d, false);
        set(d, "loot", "enabled", value(true));
        set(d, "loot", "preset", value("custom"));
        set(d, "loot", "chase_jewelry_rarity", value(true));
        set(d, "perfect", "enabled", value(true));
        set(d, "perfect", "affix_tiers", value("perfect"));
        for k in ["set", "magic_rare", "superior", "runeword", "crafted", "auto_affixes", "property_groups"] {
            set(d, "perfect", k, value(false));
        }
        set(d, "perfect", "unique", value(true));
    }),
    ("stash keep + cube", |d| {
        all(d, false);
        set(d, "stash", "enabled", value(true));
        set(d, "stash", "advanced_tabs", value("keep"));
        set(d, "cube", "enabled", value(true));
    }),
    ("stash merge + cube", |d| {
        all(d, false);
        set(d, "stash", "enabled", value(true));
        set(d, "stash", "advanced_tabs", value("Merge"));
        set(d, "cube", "enabled", value(true));
    }),
    ("stash merge only", |d| {
        all(d, false);
        set(d, "stash", "enabled", value(true));
        set(d, "stash", "advanced_tabs", value("merge"));
    }),
    ("stash keep only", |d| {
        all(d, false);
        set(d, "stash", "enabled", value(true));
        set(d, "stash", "advanced_tabs", value("keep"));
    }),
    ("cube only + item level", |d| {
        all(d, false);
        set(d, "cube", "enabled", value(true));
        set(d, "item_level", "enabled", value(true));
    }),
    ("mod off", |d| all(d, false)),
];

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(rel) = p.strip_prefix(dir) {
                    out.push(rel.to_path_buf());
                }
            }
        }
    }
    out.sort();
    out
}

fn compare(a: &Path, b: &Path) -> Vec<String> {
    let (fa, fb) = (files(a), files(b));
    let mut diffs = Vec::new();
    for f in fa.iter().filter(|f| !fb.contains(f)) {
        diffs.push(format!("only from Python: {}", f.display()));
    }
    for f in fb.iter().filter(|f| !fa.contains(f)) {
        diffs.push(format!("only from Rust: {}", f.display()));
    }
    for f in fa.iter().filter(|f| fb.contains(f)) {
        let (x, y) = (std::fs::read(a.join(f)).unwrap_or_default(), std::fs::read(b.join(f)).unwrap_or_default());
        if x != y {
            let (lx, ly): (Vec<&[u8]>, Vec<&[u8]>) = (x.split(|&c| c == b'\n').collect(), y.split(|&c| c == b'\n').collect());
            let line = lx.iter().zip(ly.iter()).position(|(p, q)| p != q).unwrap_or(lx.len().min(ly.len()));
            let show = |v: &Vec<&[u8]>| v.get(line).map(|l| String::from_utf8_lossy(l).chars().take(160).collect::<String>()).unwrap_or_default();
            diffs.push(format!(
                "{} differs at line {} ({} vs {} bytes)\n      py: {}\n      rs: {}",
                f.display(),
                line + 1,
                x.len(),
                y.len(),
                show(&lx),
                show(&ly)
            ));
        }
    }
    diffs
}

/// Returns true when every variant matched. Prints progress with `out`.
pub fn run(root: &Path, python: &[String], out: &mut dyn FnMut(&str)) -> Result<bool, String> {
    let base_text = std::fs::read_to_string(root.join("settings.toml")).map_err(|e| e.to_string())?;
    let tmp = std::env::temp_dir().join(format!("sptuned-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut ok = true;
    for (i, (label, edit)) in VARIANTS.iter().enumerate() {
        let mut dirs = Vec::new();
        for who in ["py", "rs"] {
            let mut doc: DocumentMut = base_text.parse().map_err(|e| format!("settings.toml: {e}"))?;
            edit(&mut doc);
            let game = tmp.join(format!("{i}-{who}"));
            std::fs::create_dir_all(&game).map_err(|e| e.to_string())?;
            doc["game_dir"] = value(game.display().to_string());
            let sp = tmp.join(format!("settings-{i}-{who}.toml"));
            std::fs::write(&sp, doc.to_string()).map_err(|e| e.to_string())?;
            if who == "py" {
                let mut cmd = Command::new(&python[0]);
                cmd.args(&python[1..]).arg(root.join("build.py")).arg("--settings").arg(&sp).current_dir(root);
                let o = cmd.output().map_err(|e| format!("can't run Python: {e}"))?;
                if !o.status.success() {
                    out(&format!("FAIL {label}: python build.py failed\n{}", String::from_utf8_lossy(&o.stderr)));
                    ok = false;
                }
            } else if let Err(e) = super::run(root, &sp, Opts::default(), &mut |_| {}) {
                out(&format!("FAIL {label}: Rust build failed: {e}"));
                ok = false;
            }
            dirs.push(game.join("mods"));
        }
        let diffs = compare(&dirs[0], &dirs[1]);
        let n = files(&dirs[0]).len();
        if diffs.is_empty() && n > 0 || (diffs.is_empty() && *label == "mod off") {
            out(&format!("OK   {label} ({n} files identical)"));
        } else {
            ok = false;
            out(&format!("DIFF {label}"));
            for d in diffs.iter().take(8) {
                out(&format!("    {d}"));
            }
        }
    }
    if ok {
        let _ = std::fs::remove_dir_all(&tmp);
    } else {
        out(&format!("outputs kept in {}", tmp.display()));
    }
    Ok(ok)
}
