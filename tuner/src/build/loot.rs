//! Loot part, a port of tools/loot.py (apply).

use super::table::*;
use std::collections::HashMap;

const KEY_CODES: [&str; 3] = ["pk1", "pk2", "pk3"];
const ESSENCE_CODES: [&str; 4] = ["tes", "ceh", "bet", "fed"];
const STATUE_PREFIX: &str = "Ancient Statue";
const SUNDER_TC: &str = "Sunder Charms";
const JEWELRY_TCS: [&str; 3] = ["Jewelry A", "Jewelry B", "Jewelry C"];

const CHASE_RARITY: [(&str, i64); 9] = [
    ("The Stone of Jordan", 10),
    ("Bul Katho's Wedding Band", 10),
    ("Wisp", 5),
    ("Mara's Kaleidoscope", 10),
    ("Highlord's Wrath", 10),
    ("The Cat's Eye", 10),
    ("Atma's Scarab", 10),
    ("Metalgrid", 8),
    ("Seraph's Hymn", 8),
];

/// A settings number as Python sees it: int or float (prints "4" vs "4.0").
#[derive(Clone, Copy, Debug)]
pub enum Num {
    I(i64),
    F(f64),
}

impl Num {
    pub fn f(self) -> f64 {
        match self {
            Num::I(i) => i as f64,
            Num::F(x) => x,
        }
    }
    pub fn is_one(self) -> bool {
        self.f() == 1.0
    }
    pub fn truthy(self) -> bool {
        self.f() != 0.0
    }
}

impl std::fmt::Display for Num {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Num::I(i) => write!(f, "{i}"),
            Num::F(x) if x.fract() == 0.0 && x.abs() < 1e16 => write!(f, "{x:.1}"),
            Num::F(x) => write!(f, "{x}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LootParams {
    pub uber_keys_mult: Num,
    pub ancient_statue_mult: Num,
    pub sunder_mult: Num,
    pub sunder_even_types: bool,
    pub essence_mult: Num,
    pub jewelry_mult: Num,
    pub jewelry_unique_mod: Num,
    pub jewelry_set_mod: Num,
    pub chase_jewelry_rarity: bool,
}

pub fn preset(name: &str) -> Option<LootParams> {
    use Num::I;
    let (k, s, su, even, e, j, ju, js) = match name {
        "mild" => (2, 2, 2, false, 1, 1, 992, 768),
        "sp" => (4, 3, 4, true, 2, 2, 1000, 896),
        "generous" => (8, 5, 8, true, 3, 3, 1008, 960),
        _ => return None,
    };
    Some(LootParams {
        uber_keys_mult: I(k),
        ancient_statue_mult: I(s),
        sunder_mult: I(su),
        sunder_even_types: even,
        essence_mult: I(e),
        jewelry_mult: I(j),
        jewelry_unique_mod: I(ju),
        jewelry_set_mod: I(js),
        chase_jewelry_rarity: true,
    })
}

impl LootParams {
    /// "k=v, ..." in build.py's order and format.
    pub fn describe(&self) -> String {
        let b = |x: bool| if x { "True" } else { "False" };
        format!(
            "uber_keys_mult={}, ancient_statue_mult={}, sunder_mult={}, sunder_even_types={}, essence_mult={}, jewelry_mult={}, jewelry_unique_mod={}, jewelry_set_mod={}, chase_jewelry_rarity={}",
            self.uber_keys_mult,
            self.ancient_statue_mult,
            self.sunder_mult,
            b(self.sunder_even_types),
            self.essence_mult,
            self.jewelry_mult,
            self.jewelry_unique_mod,
            self.jewelry_set_mod,
            b(self.chase_jewelry_rarity)
        )
    }
}

struct Cols {
    picks: usize,
    nodrop: usize,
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
    Ok(Cols { picks: col(h, "Picks")?, nodrop: col(h, "NoDrop")?, item, prob })
}

/// (slot 0..9, unquoted name, weight) for filled entries.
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

fn boost(tcs: &mut Table, c: &Cols, matches: &dyn Fn(&str) -> bool, mult: Num) -> Res<Vec<String>> {
    if mult.is_one() {
        return Ok(vec![]);
    }
    let m = mult.f();
    let mut log = Vec::new();
    for r in tcs.iter_mut().skip(1) {
        if r.is_empty() || r[0].is_empty() || num(&r[c.picks])? <= 0 {
            continue;
        }
        let mut hits: Vec<(usize, String, i64)> = entries(r, c)?.into_iter().filter(|e| matches(&e.1)).collect();
        if hits.is_empty() {
            continue;
        }
        let mut nd = num(&r[c.nodrop])?;
        let mut added: i64 = hits.iter().map(|(_, _, p)| pyround(*p as f64 * m) - p).sum();
        if nd != 0 && nd < added {
            for (k, _, p) in entries(r, c)? {
                r[c.prob[k]] = (p * 10).to_string();
            }
            nd *= 10;
            for h in hits.iter_mut() {
                h.2 *= 10;
            }
            added *= 10;
        }
        for (k, _, p) in &hits {
            r[c.prob[*k]] = pyround(*p as f64 * m).to_string();
        }
        let mut note = "";
        if nd != 0 {
            r[c.nodrop] = (nd - added).max(0).to_string();
            if nd < added {
                note = " (NoDrop exhausted, other drops slightly reduced)";
            }
        } else if added != 0 {
            note = " (no NoDrop, other drops slightly reduced)";
        }
        let names: Vec<&str> = hits.iter().map(|h| h.1.as_str()).collect();
        log.push(format!("{}: {} x{}{}", r[0], names.join(", "), mult, note));
    }
    Ok(log)
}

fn grow_in_good(tcs: &mut Table, c: &Cols, matches: &dyn Fn(&str) -> bool, mult: Num) -> Res<Vec<String>> {
    if mult.is_one() {
        return Ok(vec![]);
    }
    let m = mult.f();
    let mut growth: HashMap<String, f64> = HashMap::new();
    let mut growth_n = 0usize;
    for r in tcs.iter_mut().skip(1) {
        if r.is_empty() || !r[0].contains(" Good") {
            continue;
        }
        let ents = entries(r, c)?;
        let old: i64 = ents.iter().map(|e| e.2).sum();
        let mut new = 0i64;
        for (k, n, mut p) in ents {
            if matches(&n) {
                p = pyround(p as f64 * m);
                r[c.prob[k]] = p.to_string();
            }
            new += p;
        }
        if new != old {
            if growth.insert(r[0].clone(), new as f64 / old as f64).is_none() {
                growth_n += 1;
            }
        }
    }
    for r in tcs.iter_mut().skip(1) {
        if r.is_empty() || r[0].is_empty() || num(&r[c.picks])? <= 0 {
            continue;
        }
        let ents = entries(r, c)?;
        let hits: Vec<&(usize, String, i64)> = ents.iter().filter(|e| growth.contains_key(&e.1)).collect();
        if hits.is_empty() {
            continue;
        }
        for (k, _, p) in &ents {
            r[c.prob[*k]] = (p * 10).to_string();
        }
        let nd = num(&r[c.nodrop])? * 10;
        let mut added = 0i64;
        for (k, n, p) in hits {
            let w = p * 10;
            let nw = pyround(w as f64 * growth[n]);
            added += nw - w;
            r[c.prob[*k]] = nw.to_string();
        }
        if nd != 0 {
            r[c.nodrop] = (nd - added).max(0).to_string();
        }
    }
    Ok(vec![format!("jewelry x{mult} in {growth_n} gem/jewelry/rune tables")])
}

fn jewelry_quality(tcs: &mut Table, h: &HashMap<String, usize>, unique_mod: Num, set_mod: Num) -> Res<()> {
    let (u, s) = (col(h, "Unique")?, col(h, "Set")?);
    for r in tcs.iter_mut().skip(1) {
        if !r.is_empty() && JEWELRY_TCS.contains(&r[0].as_str()) {
            if unique_mod.truthy() {
                r[u] = unique_mod.to_string();
            }
            if set_mod.truthy() {
                r[s] = set_mod.to_string();
            }
        }
    }
    Ok(())
}

fn jewelry_rarity(uniques: &mut Table) -> Res<Vec<String>> {
    let uh = header(uniques);
    let rc = col(&uh, "rarity")?;
    let mut log = Vec::new();
    for r in uniques.iter_mut().skip(1) {
        if r.is_empty() {
            continue;
        }
        if let Some((_, v)) = CHASE_RARITY.iter().find(|(n, _)| *n == r[0]) {
            let old = std::mem::replace(&mut r[rc], v.to_string());
            log.push(format!("{}: rarity {old} -> {v}", r[0]));
        }
    }
    Ok(log)
}

pub fn apply(tcs: &mut Table, uniques: &mut Table, p: &LootParams) -> Res<Vec<String>> {
    let h = header(tcs);
    let c = cols(&h)?;
    let mut log = Vec::new();
    log.extend(boost(tcs, &c, &|n| KEY_CODES.contains(&n), p.uber_keys_mult)?);
    log.extend(boost(tcs, &c, &|n| n.starts_with(STATUE_PREFIX), p.ancient_statue_mult)?);
    log.extend(boost(tcs, &c, &|n| n == SUNDER_TC, p.sunder_mult)?);
    log.extend(boost(tcs, &c, &|n| ESSENCE_CODES.contains(&n), p.essence_mult)?);
    if p.sunder_even_types {
        for r in tcs.iter_mut().skip(1) {
            if !r.is_empty() && r[0] == SUNDER_TC {
                for (k, _, _) in entries(r, &c)? {
                    r[c.prob[k]] = "1".into();
                }
                log.push("Sunder Charms: all six types equally likely".into());
            }
        }
    }
    log.extend(grow_in_good(tcs, &c, &|n| JEWELRY_TCS.contains(&n), p.jewelry_mult)?);
    jewelry_quality(tcs, &h, p.jewelry_unique_mod, p.jewelry_set_mod)?;
    if p.chase_jewelry_rarity {
        log.extend(jewelry_rarity(uniques)?);
    }
    Ok(log)
}
