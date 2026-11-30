//! Mercs and Base MF parts, ports of tools/mercs.py and tools/basemf.py.

use super::table::*;

// ------------------------------------------------------------------ mercs
pub fn mercs(hireling: &mut Table, fraction: f64) -> Res<Vec<String>> {
    if fraction >= 1.0 {
        return Ok(vec![]);
    }
    let h = header(hireling);
    let (div_c, max_c) = (col(&h, "resurrectcostdivisor")?, col(&h, "resurrectcostmax")?);
    let mut seen: Vec<((i64, i64, i64, i64), usize)> = Vec::new();
    for r in hireling.iter_mut().skip(1) {
        if r[div_c].trim().is_empty() {
            continue;
        }
        let (div, cap) = (num(&r[div_c])?, num(&r[max_c])?);
        let new_div = pyround(div as f64 / fraction).max(1);
        let new_cap = pyround(cap as f64 * fraction);
        r[div_c] = new_div.to_string();
        r[max_c] = new_cap.to_string();
        let key = (div, cap, new_div, new_cap);
        match seen.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => seen.push((key, 1)),
        }
    }
    Ok(seen
        .into_iter()
        .map(|((d, c, nd, nc), n)| format!("{n} rows: divisor {d} -> {nd} (cost x{:.3}), max {c} -> {nc}", d as f64 / nd as f64))
        .collect())
}

// ---------------------------------------------------------------- base MF
const QUALITIES: [(&str, Option<i64>); 4] = [("Unique", Some(250)), ("Set", Some(500)), ("Rare", Some(600)), ("Magic", None)];
const CARRIER: &str = "Kick";
const STATE: &str = "sptuned_basemf";

fn add_state(states: &mut Table) -> Res<()> {
    let h = header(states);
    let (sc, idc) = (col(&h, "state")?, col(&h, "*ID")?);
    if states.iter().skip(1).any(|r| !r.is_empty() && r[sc] == STATE) {
        return Ok(());
    }
    let ids = states
        .iter()
        .skip(1)
        .filter(|r| !r.is_empty() && !r[idc].trim().is_empty() && r[idc].trim().bytes().all(|b| b.is_ascii_digit()))
        .map(|r| num(&r[idc]))
        .collect::<Res<Vec<i64>>>()?;
    let mut row = vec![String::new(); states[0].len()];
    row[sc] = STATE.into();
    row[idc] = (ids.into_iter().max().ok_or("states.txt has no ids")? + 1).to_string();
    if let Some(&e) = h.get("*eol") {
        row[e] = "0".into();
    }
    states.push(row);
    Ok(())
}

pub fn additive(skills: &mut Table, states: &mut Table, mf: i64) -> Res<Vec<String>> {
    if mf <= 0 {
        return Ok(vec![]);
    }
    add_state(states)?;
    let h = header(skills);
    let skill_c = col(&h, "skill")?;
    for r in skills.iter_mut().skip(1) {
        if r.is_empty() || r[skill_c] != CARRIER {
            continue;
        }
        for i in 1..15 {
            if !r[col(&h, &format!("passivestat{i}"))?].trim().is_empty() {
                return Err(format!("{CARRIER} already has passive stats; pick another carrier"));
            }
        }
        r[col(&h, "passive")?] = "1".into();
        r[col(&h, "passivestate")?] = STATE.into();
        r[col(&h, "passivestat1")?] = "item_magicbonus".into();
        r[col(&h, "passivecalc1")?] = mf.to_string();
        return Ok(vec![format!("{CARRIER} is a passive +{mf}% Magic Find on every character (adds to worn MF)")]);
    }
    Err(format!("skill '{CARRIER}' not found in skills.txt"))
}

fn effective(mf: i64, cap: Option<i64>) -> i64 {
    match cap {
        None => mf,
        Some(c) => mf * c / (mf + c),
    }
}

fn best_pair(ratio: i64, div: i64, f: f64, mn: i64) -> (f64, i64, i64) {
    // Python: max(float, int) keeps the first argument on ties; equal values either way.
    let target: Vec<f64> = (0..99)
        .map(|d: i64| {
            let a = (ratio - d / div) as f64 * 128.0 / f;
            if (mn as f64) > a { mn as f64 } else { a }
        })
        .collect();
    let (r0, d0) = (ratio as f64 / f, div as f64 * f);
    let mut best: Option<(f64, i64, i64)> = None;
    for r in (r0 as i64 - 3).max(1)..(r0 as i64 + 4) {
        for dv in (d0 as i64 - 3).max(1)..(d0 as i64 + 5) {
            let mut err = f64::NEG_INFINITY;
            for (d, t) in target.iter().enumerate() {
                let c = ((r - d as i64 / dv) * 128).max(mn) as f64;
                let e = (c / t - 1.0).abs();
                if e > err {
                    err = e;
                }
            }
            if best.is_none_or(|b| err < b.0) {
                best = Some((err, r, dv));
            }
        }
    }
    best.unwrap()
}

pub fn table_mode(itemratio: &mut Table, mf: i64) -> Res<Vec<String>> {
    if mf <= 0 {
        return Ok(vec![]);
    }
    let h = header(itemratio);
    let mut log = Vec::new();
    for (q, cap) in QUALITIES {
        let e = effective(mf, cap);
        let f = (100 + e) as f64 / 100.0;
        let (qc, dc, mc) = (col(&h, q)?, col(&h, &format!("{q}Divisor"))?, col(&h, &format!("{q}Min"))?);
        let mut worst = 0.0f64;
        for r in itemratio.iter_mut().skip(1) {
            if r.is_empty() || r[qc].trim().is_empty() {
                continue;
            }
            let (err, ratio, div) = best_pair(num(&r[qc])?, num(&r[dc])?, f, num(&r[mc])?);
            r[qc] = ratio.to_string();
            r[dc] = div.to_string();
            worst = worst.max(err);
        }
        log.push(format!("{}: like {e}% effective MF (x{f:.2} chance, within {:.0}%)", q.to_lowercase(), worst * 100.0));
    }
    Ok(log)
}

// ------------------------------------------------------------- item level
// Port of tools/itemlevel.py: ShowLevel=1 so the game prints the item level in the name.
pub const ITEM_LEVEL_SWITCHES: [&str; 5] = ["weapons", "armor", "jewelry", "charms", "jewels"];
const MISC_CODES: [(&str, &[&str]); 3] = [("jewelry", &["amu", "rin"]), ("charms", &["cm1", "cm2", "cm3"]), ("jewels", &["jew"])];

/// One flag per entry of ITEM_LEVEL_SWITCHES, same order.
pub type ItemLevelParams = [bool; 5];

fn il_on(p: &ItemLevelParams, switch: &str) -> bool {
    ITEM_LEVEL_SWITCHES.iter().position(|s| *s == switch).is_some_and(|i| p[i])
}

fn show(rows: &mut Table, pick: impl Fn(&Row, &std::collections::HashMap<String, usize>) -> bool) -> Res<usize> {
    let h = header(rows);
    let (sl, code) = (col(&h, "ShowLevel")?, col(&h, "code")?);
    let mut n = 0;
    for r in rows.iter_mut().skip(1) {
        if !r[code].is_empty() && pick(r, &h) && r[sl] != "1" {
            r[sl] = "1".into();
            n += 1;
        }
    }
    Ok(n)
}

fn misc_codes(p: &ItemLevelParams) -> Vec<&'static str> {
    let mut codes: Vec<&str> = MISC_CODES.iter().filter(|(k, _)| il_on(p, k)).flat_map(|(_, cs)| cs.iter().copied()).collect();
    codes.sort_unstable();
    codes
}

/// Mutates weapons / armor / misc in place (only those `item_level_needed` lists). Returns change lines.
pub fn item_level(tables: &mut [(&'static str, Table)], p: &ItemLevelParams) -> Res<Vec<String>> {
    let get = |tables: &[(&'static str, Table)], name: &str| -> Res<usize> {
        tables.iter().position(|(n, _)| *n == name).ok_or_else(|| format!("item level: table {name} not loaded"))
    };
    let mut log = Vec::new();
    if il_on(p, "weapons") {
        let i = get(tables, "weapons")?;
        let tc = col(&header(&tables[i].1), "type")?;
        // throwing potions (gas / oil) stay as they are
        let n = show(&mut tables[i].1, |r, _| r[tc] != "tpot")?;
        log.push(format!("weapons: {n} item types show their level"));
    }
    if il_on(p, "armor") {
        let i = get(tables, "armor")?;
        let n = show(&mut tables[i].1, |_, _| true)?;
        log.push(format!("armor: {n} item types show their level"));
    }
    let codes = misc_codes(p);
    if !codes.is_empty() {
        let i = get(tables, "misc")?;
        let n = show(&mut tables[i].1, |r, h| codes.contains(&r[h["code"]].as_str()))?;
        log.push(format!("misc: {n} item types show their level ({})", codes.join(", ")));
    }
    Ok(log)
}

pub fn item_level_needed(p: &ItemLevelParams) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = ["weapons", "armor"].into_iter().filter(|t| il_on(p, t)).collect();
    if MISC_CODES.iter().any(|(k, _)| il_on(p, k)) {
        out.push("misc");
    }
    out
}
