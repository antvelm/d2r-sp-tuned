//! Expected runes per treasure class pick (port of tools/tc_calc.py), for the floor check.

use super::table::*;
use std::collections::HashMap;

pub const RUNE_NAMES: [&str; 34] = [
    "", "El", "Eld", "Tir", "Nef", "Eth", "Ith", "Tal", "Ral", "Ort", "Thul", "Amn", "Sol", "Shael", "Dol", "Hel",
    "Io", "Lum", "Ko", "Fal", "Lem", "Pul", "Um", "Mal", "Ist", "Gul", "Vex", "Ohm", "Lo", "Sur", "Ber", "Jah",
    "Cham", "Zod",
];

pub struct Tc {
    pub picks: i64,
    pub nodrop: i64,
    pub entries: Vec<(String, i64)>,
}

pub struct Tcs {
    pub map: HashMap<String, Tc>,
    pub order: Vec<String>,
}

pub fn rows_to_tcs(rows: &Table) -> Res<Tcs> {
    let h = header(rows);
    let (picks_c, nodrop_c) = (col(&h, "Picks")?, col(&h, "NoDrop")?);
    let mut ic = Vec::new();
    for k in 1..=10 {
        ic.push((col(&h, &format!("Item{k}"))?, col(&h, &format!("Prob{k}"))?));
    }
    let mut map = HashMap::new();
    let mut order = Vec::new();
    for r in rows.iter().skip(1) {
        if r.is_empty() || r[0].is_empty() || r[0].to_lowercase() == "expansion" {
            continue;
        }
        let mut entries = Vec::new();
        for &(i, p) in &ic {
            let name = unquote(&r[i]);
            let prob = r[p].trim();
            if !name.is_empty() && !prob.is_empty() {
                entries.push((name.to_string(), num(prob)?));
            }
        }
        if !map.contains_key(&r[0]) {
            order.push(r[0].clone());
        }
        map.insert(r[0].clone(), Tc { picks: num(&r[picks_c])?, nodrop: num(&r[nodrop_c])?, entries });
    }
    Ok(Tcs { map, order })
}

fn nodrop_for_players(nodrop: i64, total: i64, players: i64) -> i64 {
    if nodrop <= 0 {
        return 0;
    }
    let n = 1 + players / 2;
    let p = nodrop as f64 / (nodrop + total) as f64;
    let pn = p.powf(n as f64);
    (total as f64 * pn / (1.0 - pn)).floor() as i64
}

fn rune_index(name: &str) -> Option<usize> {
    let d = name.strip_prefix('r')?;
    if d.len() == 2 && d.bytes().all(|b| b.is_ascii_digit()) { d.parse().ok() } else { None }
}

pub struct Calc<'a> {
    tcs: &'a Tcs,
    players: i64,
    cache: HashMap<String, [f64; 34]>,
    visiting: Vec<String>,
}

impl<'a> Calc<'a> {
    pub fn new(tcs: &'a Tcs, players: i64) -> Self {
        Self { tcs, players, cache: HashMap::new(), visiting: Vec::new() }
    }

    pub fn runes(&mut self, name: &str) -> [f64; 34] {
        if let Some(v) = self.cache.get(name) {
            return *v;
        }
        let mut v = [0.0f64; 34];
        if let Some(i) = rune_index(name) {
            if i < 34 {
                v[i] = 1.0;
            }
            return v;
        }
        let Some(tc) = self.tcs.map.get(name) else { return v };
        if self.visiting.iter().any(|n| n == name) {
            return v;
        }
        self.visiting.push(name.to_string());
        if tc.picks < 0 {
            let mut left = -tc.picks;
            for (n, prob) in &tc.entries {
                if left <= 0 {
                    break;
                }
                let cnt = (*prob).min(left);
                left -= cnt;
                let sub = self.runes(n);
                for i in 0..34 {
                    v[i] += cnt as f64 * sub[i];
                }
            }
        } else {
            let total: i64 = tc.entries.iter().map(|e| e.1).sum();
            let nd = nodrop_for_players(tc.nodrop, total, self.players);
            let denom = (total + nd) as f64;
            for (n, prob) in &tc.entries {
                let sub = self.runes(n);
                let w = *prob as f64 / denom;
                for i in 0..34 {
                    v[i] += tc.picks as f64 * w * sub[i];
                }
            }
        }
        self.visiting.pop();
        self.cache.insert(name.to_string(), v);
        v
    }
}
