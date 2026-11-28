//! Uniques part, a port of tools/uniques.py (apply + superunique_levels).

use super::table::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub fn preset_hours(name: &str) -> Option<i64> {
    match name {
        "mild" => Some(60),
        "sp" => Some(25),
        "generous" => Some(10),
        _ => None,
    }
}

/// display name -> uniqueitems.txt index (CHASE in tools/uniques.py)
pub const CHASE: &[(&str, &str)] = &[
    ("Bartuc's Cut-Throat", "Cutthroat1"),
    ("Titan's Revenge", "Titan's Revenge"),
    ("Lycander's Aim", "Lycander's Aim"),
    ("Lycander's Flank", "Lycander's Flank"),
    ("Arreat's Face", "Arreat's Face"),
    ("Jalal's Mane", "Jalal's Mane"),
    ("Homunculus", "Homunculus"),
    ("Herald of Zakarum", "Herald of Zakarum"),
    ("The Oculus", "The Oculus"),
    ("Jade Talon", "Jadetalon"),
    ("Spirit Keeper", "Spiritkeeper"),
    ("Ravenlore", "Ravenlore"),
    ("Eschuta's Temper", "Eschuta's temper"),
    ("Death's Fathom", "Fathom"),
    ("Thunderstroke", "Thunderstroke"),
    ("Alma Negra", "Alma Negra"),
    ("Harlequin Crest (Shako)", "Harlequin Crest"),
    ("Vampire Gaze", "Vampiregaze"),
    ("Andariel's Visage", "Andariel's Visage"),
    ("Crown of Ages", "Crown of Ages"),
    ("Nightwing's Veil", "Nightwing's Veil"),
    ("Griffon's Eye", "Griffon's Eye"),
    ("Kira's Guardian", "Kira's Guardian"),
    ("Skin of the Vipermagi", "Skin of the Vipermagi"),
    ("Shaftstop", "Shaftstop"),
    ("Duriel's Shell", "Duriel's Shell"),
    ("Guardian Angel", "Guardian Angel"),
    ("Leviathan", "Leviathan"),
    ("Arkaine's Valor", "Arkaine's Valor"),
    ("Ormus' Robes", "Ormus' Robes"),
    ("Templar's Might / Tyrael's Might", "Templar's Might"),
    ("Chance Guards", "Chance Guards"),
    ("Magefist", "Magefist"),
    ("Frostburn", "Frostburn"),
    ("Dracul's Grasp", "Dracul's Grasp"),
    ("Steelrend", "Steelrend"),
    ("String of Ears", "String of Ears"),
    ("Snowclash", "Snowclash"),
    ("Thundergod's Vigor", "Thudergod's Vigor"),
    ("Nosferatu's Coil", "Nosferatu's Coil"),
    ("Verdungo's Hearty Cord", "Verdugo's Hearty Cord"),
    ("Arachnid Mesh", "Arachnid Mesh"),
    ("Waterwalk", "Waterwalk"),
    ("Silkweave", "Silkweave"),
    ("War Traveler", "Wartraveler"),
    ("Gore Rider", "Gorerider"),
    ("Sandstorm Trek", "Sandstorm Trek"),
    ("Marrowwalk", "Marrowwalk"),
    ("Lidless Wall", "Lidless Wall"),
    ("Stormshield", "Stormshield"),
    ("Buriza-Do Kyanon", "Buriza-Do Kyanon"),
    ("Lightsabre", "Lightsabre"),
    ("Wizardspike", "Wizardspike"),
    ("Heaven's Light", "Heaven's Light"),
    ("Death's Web", "Deaths's Web"),
    ("Doombringer", "Doombringer"),
    ("Fleshripper", "Fleshripper"),
    ("Eaglehorn", "Eaglehorn"),
    ("Windforce", "Windforce"),
    ("The Reaper's Toll", "The Reaper's Toll"),
    ("The Grandfather", "The Grandfather"),
    ("Tomb Reaver", "Tomb Reaver"),
    ("Stormlash", "Stormlash"),
];

const PREFIX: &str = "SP Chase";
const HOUR: [(&str, i64); 3] = [("Act 5 (H) H2H C", 900), ("Act 5 (H) Champ C", 80), ("Act 5 (H) Unique C", 20)];
const AUTO_PREFIXES: [&str; 16] =
    ["weap", "armo", "bow", "mele", "mac", "spea", "pole", "swor", "axe", "jav", "staf", "scep", "wand", "knif", "club", "hamm"];
const DIFFS: [&str; 3] = ["", "(N)", "(H)"];

const SUPERUNIQUE_LAIRS: [(&str, &str); 11] = [
    ("The Countess", "Tower Cellar Level 5"),
    ("The Smith", "Barracks"),
    ("Griswold", "Tristram"),
    ("The Cow King", "Moo Moo Farm"),
    ("The Feature Creep", "River of Flame"),
    ("Ismail Vilehand", "Travincal"),
    ("Geleb Flamefinger", "Travincal"),
    ("Bremm Sparkfist", "Travincal"),
    ("Toorc Icefist", "Travincal"),
    ("Wyand Voidfinger", "Travincal"),
    ("Maffer Dragonhand", "Travincal"),
];

fn is_auto_tc(n: &str) -> bool {
    let l = n.to_lowercase();
    AUTO_PREFIXES.iter().any(|p| {
        l.strip_prefix(p).is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    })
}

pub struct Item {
    #[allow(dead_code)]
    pub idx: String,
    pub code: String,
    pub lvl: i64,
    pub w: i64,
}

struct Cols {
    picks: usize,
    nodrop: usize,
    level: usize,
    unique: usize,
    item: Vec<usize>,
    prob: Vec<usize>,
}

fn cols(h: &HashMap<String, usize>) -> Res<Cols> {
    let mut item = Vec::new();
    let mut prob = Vec::new();
    for k in 1..=10 {
        item.push(col(h, &format!("Item{k}"))?);
        prob.push(col(h, &format!("Prob{k}"))?);
    }
    Ok(Cols {
        picks: col(h, "Picks")?,
        nodrop: col(h, "NoDrop")?,
        level: col(h, "level")?,
        unique: col(h, "Unique")?,
        item,
        prob,
    })
}

fn entries(r: &Row, c: &Cols) -> Res<Vec<(usize, String, i64)>> {
    let mut out = Vec::new();
    for k in 0..10 {
        let (n, p) = (r[c.item[k]].trim(), r[c.prob[k]].trim());
        if !n.is_empty() && !p.is_empty() {
            out.push((k, n.trim_matches('"').to_string(), num(p)?));
        }
    }
    Ok(out)
}

pub fn resolve(names: &[String], uniques: &Table) -> Res<(Vec<Item>, Vec<String>)> {
    let uh = header(uniques);
    let (sp, rc, cc, lc) = (col(&uh, "spawnable")?, col(&uh, "rarity")?, col(&uh, "code")?, col(&uh, "lvl")?);
    let by_index = name_index(uniques);
    let mut rar: HashMap<String, Vec<i64>> = HashMap::new();
    for r in uniques.iter().skip(1) {
        if !r.is_empty() && !r[0].is_empty() && r[sp] == "1" && num(&r[rc])? > 0 {
            rar.entry(r[cc].clone()).or_default().push(num(&r[rc])?);
        }
    }
    let (mut out, mut missing, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
    for n in names {
        let idx = CHASE
            .iter()
            .find(|(d, _)| d == n)
            .or_else(|| CHASE.iter().find(|(d, _)| d.to_lowercase() == n.to_lowercase()))
            .map(|(_, i)| i.to_string())
            .unwrap_or_else(|| n.clone());
        let r = by_index.get(&idx).map(|&i| &uniques[i]);
        let r = match r {
            Some(r) if r[sp] == "1" && num(&r[rc])? > 0 => r,
            _ => {
                missing.push(n.clone());
                continue;
            }
        };
        let code = r[cc].clone();
        if !seen.insert(code.clone()) {
            continue;
        }
        let sib: i64 = rar.get(&code).map(|v| v.iter().sum()).unwrap_or(0);
        let w = pyround(sib as f64 / num(&r[rc])? as f64).max(1);
        out.push(Item { idx, code, lvl: num(&r[lc])?, w });
    }
    Ok((out, missing))
}

fn equipment_tcs(tcs: &Table, c: &Cols) -> Res<HashSet<String>> {
    let rows = name_order(tcs);
    let mut eq = HashSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for (name, ri) in &rows {
            let r = &tcs[*ri];
            if eq.contains(name) || num(&r[c.picks])? <= 0 || num(&r[c.nodrop])? != 0 {
                continue;
            }
            let ents = entries(r, c)?;
            if !ents.is_empty() && ents.iter().all(|(_, n, _)| is_auto_tc(n) || eq.contains(n)) {
                eq.insert(name.clone());
                changed = true;
            }
        }
    }
    Ok(eq)
}

fn boss_levels(monstats: &Table) -> Res<HashMap<String, i64>> {
    let mh = header(monstats);
    let boss = col(&mh, "boss")?;
    let mut out: HashMap<String, i64> = HashMap::new();
    for m in monstats.iter().skip(1) {
        if m.is_empty() || m[boss] != "1" {
            continue;
        }
        for d in DIFFS {
            let lv = mh.get(&format!("Level{d}")).map(|&i| m[i].as_str()).unwrap_or("");
            if lv.trim().is_empty() {
                continue;
            }
            for (c, &i) in &mh {
                if c.starts_with("TreasureClass") && c.ends_with(d) && (!d.is_empty() || !c.contains('(')) {
                    let t = m[i].trim();
                    if !t.is_empty() {
                        let v = num(lv)?;
                        let e = out.entry(t.to_string()).or_insert(999);
                        *e = (*e).min(v);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// TC name -> monster level for the superunique lair tables (Nightmare and Hell).
pub fn superunique_levels(excel: &Path) -> HashMap<String, i64> {
    let (Ok(su), Ok(lv)) = (read_table(&excel.join("superuniques.txt")), read_table(&excel.join("levels.txt"))) else {
        return HashMap::new();
    };
    let (sh, lh) = (header(&su), header(&lv));
    let Some(&name_c) = lh.get("LevelName") else { return HashMap::new() };
    let mut area: HashMap<&str, &Row> = HashMap::new();
    for r in lv.iter().skip(1) {
        if !r.is_empty() && !r[name_c].is_empty() {
            area.entry(r[name_c].as_str()).or_insert(r);
        }
    }
    let mut out: HashMap<String, i64> = HashMap::new();
    for r in su.iter().skip(1) {
        let Some((_, lair)) = SUPERUNIQUE_LAIRS.iter().find(|(n, _)| *n == r[0]) else { continue };
        let Some(a_row) = area.get(lair) else { continue };
        for d in ["(N)", "(H)"] {
            let Some(&ac) = lh.get(&format!("MonLvlEx{d}")) else { continue };
            let a = a_row[ac].trim();
            if a.is_empty() {
                continue;
            }
            let Ok(a) = a.parse::<i64>() else { continue };
            for c in [format!("TC{d}"), format!("TC{d} Desecrated")] {
                let t = sh.get(&c).map(|&i| r[i].trim()).unwrap_or("");
                if !t.is_empty() {
                    let e = out.entry(t.to_string()).or_insert(999);
                    *e = (*e).min(a + 3);
                }
            }
        }
    }
    out
}

fn children_levels(tcs: &Table, c: &Cols, boss_lv: &HashMap<String, i64>) -> Res<HashMap<String, i64>> {
    let rows = name_index(tcs);
    let mut out = boss_lv.clone();
    let mut stack: Vec<String> = boss_lv.keys().cloned().collect();
    while let Some(n) = stack.pop() {
        let Some(&ri) = rows.get(&n) else { continue };
        for (_, ch, _) in entries(&tcs[ri], c)? {
            if rows.contains_key(&ch) && out.get(&ch).is_none_or(|&v| v > out[&n]) {
                out.insert(ch.clone(), out[&n]);
                stack.push(ch);
            }
        }
    }
    Ok(out)
}

fn gate(name: &str, row: &Row, c: &Cols, eq_rows: &[&Row], lv_of: &HashMap<String, i64>) -> Res<i64> {
    if let Some(&v) = lv_of.get(name) {
        return Ok(v);
    }
    let lv = row[c.level].trim();
    let mut g = if !lv.is_empty() {
        num(lv)?
    } else {
        let mut m: Option<i64> = None;
        for r in eq_rows {
            let v = num(&r[c.level])?;
            m = Some(m.map_or(v, |x| x.max(v)));
        }
        m.unwrap_or(0) - 3
    };
    if name.contains("Citem") {
        g += 2;
    } else if name.contains("Uitem") {
        g += 3;
    }
    Ok(g)
}

fn fill(row: &mut Row, c: &Cols, ents: &[(String, i64)]) {
    row[c.picks] = "1".into();
    row[c.unique] = "1024".into();
    for (j, (n, p)) in ents.iter().enumerate() {
        row[c.item[j]] = n.clone();
        row[c.prob[j]] = p.to_string();
    }
}

fn insert(
    tcs: &mut Table,
    c: &Cols,
    items: &[&Item],
    k: f64,
    seed_boss: &HashMap<String, i64>,
    lairs: &HashMap<String, i64>,
) -> Res<Vec<String>> {
    let eq = equipment_tcs(tcs, c)?;
    let rows = name_index(tcs);
    let mut seed = seed_boss.clone();
    for (t, lv) in lairs {
        let e = seed.entry(t.clone()).or_insert(999);
        *e = (*e).min(*lv);
    }
    let lv_of = children_levels(tcs, c, &seed)?;
    let mut levels: Vec<i64> = items.iter().map(|t| t.lvl).collect::<HashSet<_>>().into_iter().collect();
    levels.sort();
    let mut log = Vec::new();
    // (row index, entries, equipment entries, top level)
    let mut targets: Vec<(usize, Vec<(usize, String, i64)>, Vec<(usize, String, i64)>, i64)> = Vec::new();
    for ri in 1..tcs.len() {
        let r = &tcs[ri];
        if r.is_empty() || r[0].is_empty() || eq.contains(&r[0]) || r[0].starts_with(PREFIX) || num(&r[c.picks])? <= 0 {
            continue;
        }
        let ents = entries(r, c)?;
        let eq_ents: Vec<(usize, String, i64)> = ents.iter().filter(|e| eq.contains(&e.1)).cloned().collect();
        if eq_ents.is_empty() {
            continue;
        }
        let eq_rows: Vec<&Row> = eq_ents.iter().map(|e| &tcs[rows[&e.1]]).collect();
        let g = gate(&r[0], r, c, &eq_rows, &lv_of)?;
        let Some(top) = levels.iter().copied().filter(|&lv| lv <= g).max() else { continue };
        if ents.len() >= 10 {
            log.push(format!("{}: no free slot, skipped", r[0]));
            continue;
        }
        targets.push((ri, ents, eq_ents, top));
    }

    const SCALE: i64 = 100;
    for (ri, ents, eq_ents, top) in &targets {
        let r = &mut tcs[*ri];
        let nd = num(&r[c.nodrop])? * SCALE;
        let e_sum: i64 = eq_ents.iter().map(|e| e.2).sum::<i64>() * SCALE;
        let w = pyround(k * e_sum as f64).max(1);
        for (j, _, p) in ents {
            r[c.prob[*j]] = (p * SCALE).to_string();
        }
        if nd >= w {
            r[c.nodrop] = (nd - w).to_string();
        } else {
            if nd != 0 {
                r[c.nodrop] = nd.to_string();
            }
            let mut left = w;
            let mut sorted = eq_ents.clone();
            sorted.sort_by_key(|e| -e.2); // stable, like sorted(key=-p)
            for (j, _, p) in sorted {
                let cut = left.min(p * SCALE - 1);
                r[c.prob[j]] = (p * SCALE - cut).to_string();
                left -= cut;
                if left == 0 {
                    break;
                }
            }
        }
        let slot = ents.len();
        r[c.item[slot]] = format!("{PREFIX} u{top}");
        r[c.prob[slot]] = w.to_string();
    }

    // chase tables, chained by level
    let mut new_rows: Vec<Row> = Vec::new();
    let (mut prev, mut count): (Option<i64>, i64) = (None, 0);
    for &lv in &levels {
        let here: Vec<(String, i64)> = items.iter().filter(|t| t.lvl == lv).map(|t| (t.code.clone(), t.w)).collect();
        let mut ents: Vec<(String, i64)> = prev.map(|p| vec![(format!("{PREFIX} u{p}"), count)]).unwrap_or_default();
        let chunks: Vec<&[(String, i64)]> = here.chunks(9).collect();
        if chunks.len() > 1 || ents.len() + here.len() > 10 {
            for (ci, ch) in chunks.iter().enumerate() {
                let mut sub = blank_row_like(tcs);
                sub[0] = format!("{PREFIX} u{lv} part{}", ci + 1);
                fill(&mut sub, c, ch);
                ents.push((sub[0].clone(), ch.iter().map(|x| x.1).sum()));
                new_rows.push(sub);
            }
        } else {
            ents.extend(here.iter().cloned());
        }
        let mut row = blank_row_like(tcs);
        row[0] = format!("{PREFIX} u{lv}");
        fill(&mut row, c, &ents);
        new_rows.push(row);
        count += here.iter().map(|x| x.1).sum::<i64>();
        prev = Some(lv);
    }
    let n_new = new_rows.len();
    let first = targets.iter().map(|t| t.0).min().unwrap_or(tcs.len());
    tcs.splice(first..first, new_rows);
    log.push(format!(
        "{} drop tables get a chase roll; {} chase tables, {} uniques, levels {}-{}",
        targets.len(),
        n_new,
        items.len(),
        levels.first().copied().unwrap_or(0),
        levels.last().copied().unwrap_or(0)
    ));
    Ok(log)
}

struct T {
    picks: i64,
    nd: i64,
    ents: Vec<(String, i64)>,
}

fn via_chase(t: &HashMap<String, T>, name: &str, seen: &mut Vec<String>, inside: bool) -> f64 {
    let Some(tc) = t.get(name) else {
        return if inside { 1.0 } else { 0.0 };
    };
    if seen.iter().any(|s| s == name) {
        return 0.0;
    }
    let inside = inside || name.starts_with(PREFIX);
    seen.push(name.to_string());
    let v = if tc.picks < 0 {
        let (mut left, mut s) = (-tc.picks, 0.0f64);
        for (n, w) in &tc.ents {
            let k = (*w).min(left);
            left -= k;
            s += k as f64 * via_chase(t, n, seen, inside);
        }
        s
    } else {
        let tot = (tc.ents.iter().map(|e| e.1).sum::<i64>() + tc.nd) as f64;
        let mut s = 0.0f64;
        for (n, w) in &tc.ents {
            s += *w as f64 / tot * via_chase(t, n, seen, inside);
        }
        tc.picks as f64 * s
    };
    seen.pop();
    v
}

fn chase_per_hour(tcs: &Table, c: &Cols) -> Res<f64> {
    let mut t = HashMap::new();
    for r in tcs.iter().skip(1) {
        if !r.is_empty() && !r[0].is_empty() {
            let ents = entries(r, c)?.into_iter().map(|(_, n, p)| (n, p)).collect();
            t.insert(r[0].clone(), T { picks: num(&r[c.picks])?, nd: num(&r[c.nodrop])?, ents });
        }
    }
    let mut s = 0.0f64;
    for (name, n) in HOUR {
        s += n as f64 * via_chase(&t, name, &mut Vec::new(), false);
    }
    Ok(s)
}

pub struct UniqueParams {
    pub hours_per_item: f64,
    pub hours_label: String,
    pub items: Vec<String>,
}

pub fn apply(tcs: &mut Table, uniques: &Table, p: &UniqueParams, monstats: &Table, lairs: &HashMap<String, i64>) -> Res<Vec<String>> {
    let c = cols(&header(tcs))?;
    let (items, missing) = resolve(&p.items, uniques)?;
    let mut log = Vec::new();
    if !missing.is_empty() {
        log.push(format!("unknown or unspawnable, skipped: {}", missing.join(", ")));
    }
    if items.is_empty() {
        return Ok(log);
    }
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by_key(|t| t.lvl);
    let boss = boss_levels(monstats)?;
    let mut trial = tcs.clone();
    insert(&mut trial, &c, &sorted, 0.01, &boss, lairs)?;
    let got = chase_per_hour(&trial, &c)?;
    let want = items.iter().map(|t| t.w).sum::<i64>() as f64 / p.hours_per_item;
    let k = if got != 0.0 { 0.01 * want / got } else { 0.0 };
    log.extend(insert(tcs, &c, &sorted, k, &boss, lairs)?);
    log.push(format!(
        "chase rate k={k:.4} of equipment weight: ~{:.2} chase uniques per Hell lvl-85 hour, ~1 per {} h each",
        chase_per_hour(tcs, &c)?,
        p.hours_label
    ));
    Ok(log)
}
