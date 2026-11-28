//! Bosses part, a port of tools/bosses.py (apply).

use super::table::*;
use std::collections::HashMap;

const DIFFS: [&str; 3] = ["", "(N)", "(H)"];
const TC_KINDS: [&str; 4] = ["TreasureClass", "TreasureClassChamp", "TreasureClassUnique", "TreasureClassQuest"];
const STATUE_PREFIX: &str = "Ancient Statue";

struct Tcs<'a> {
    rows: &'a mut Table,
    th: HashMap<String, usize>,
    index: HashMap<String, usize>,
}

impl Tcs<'_> {
    /// (name, weight) without unquoting, like bosses._entries.
    fn entries(&self, ri: usize) -> Res<Vec<(String, i64)>> {
        let r = &self.rows[ri];
        let mut out = Vec::new();
        for k in 1..=10 {
            let n = r[self.th[&format!("Item{k}")]].trim();
            let p = r[self.th[&format!("Prob{k}")]].trim();
            if !n.is_empty() && !p.is_empty() {
                out.push((n.to_string(), num(p)?));
            }
        }
        Ok(out)
    }

    fn insert_after(&mut self, anchor: &str, row: Row) {
        let pos = self.index[anchor] + 1;
        let name = row[0].clone();
        self.rows.insert(pos, row);
        for v in self.index.values_mut() {
            if *v >= pos {
                *v += 1;
            }
        }
        self.index.insert(name, pos);
    }

    fn has_statue(&self, name: &str, seen: &mut Vec<String>) -> Res<bool> {
        if name.starts_with(STATUE_PREFIX) {
            return Ok(true);
        }
        let Some(&ri) = self.index.get(name) else { return Ok(false) };
        if seen.iter().any(|s| s == name) {
            return Ok(false);
        }
        seen.push(name.to_string());
        let mut found = false;
        for (n, _) in self.entries(ri)? {
            if self.has_statue(&n, seen)? {
                found = true;
                break;
            }
        }
        seen.pop();
        Ok(found)
    }

    fn statue_roll(&mut self, name: &str) -> Res<String> {
        let roll = format!("{name} Statue Roll");
        if self.index.contains_key(&roll) {
            return Ok(roll);
        }
        let si = self.index[name];
        let picks = num(&self.rows[si][self.th["Picks"]])?;
        let mut kept: Vec<(String, i64)> = Vec::new();
        for (n, p) in self.entries(si)? {
            if n.starts_with(STATUE_PREFIX) {
                kept.push((n, p));
            } else if self.has_statue(&n, &mut Vec::new())? {
                let sub = self.statue_roll(&n)?;
                kept.push((sub, p));
            }
        }
        let si = self.index[name]; // may have moved
        let mut row = blank_row_like(self.rows);
        row[0] = roll.clone();
        if picks < 0 {
            row[self.th["Picks"]] = (-kept.iter().map(|k| k.1).sum::<i64>()).to_string();
        } else {
            let total: i64 = self.entries(si)?.iter().map(|e| e.1).sum::<i64>() + num(&self.rows[si][self.th["NoDrop"]])?;
            row[self.th["Picks"]] = picks.to_string();
            row[self.th["NoDrop"]] = (total - kept.iter().map(|k| k.1).sum::<i64>()).to_string();
        }
        for (j, (n, p)) in kept.iter().enumerate() {
            row[self.th[&format!("Item{}", j + 1)]] = n.clone();
            row[self.th[&format!("Prob{}", j + 1)]] = p.to_string();
        }
        self.insert_after(name, row);
        Ok(roll)
    }
}

pub fn apply(monstats: &mut Table, tcs: &mut Table, keep_statues: bool) -> Res<Vec<String>> {
    let mh = header(monstats);
    let th = header(tcs);
    for c in ["Picks", "NoDrop", "Unique", "Set", "Rare", "Magic"] {
        col(&th, c)?;
    }
    let mut index = HashMap::new();
    for (i, r) in tcs.iter().enumerate() {
        if !r.is_empty() && !r[0].is_empty() {
            index.insert(r[0].clone(), i);
        }
    }
    let mut t = Tcs { rows: tcs, th, index };
    let mut log = Vec::new();
    for mi in 1..monstats.len() {
        for d in DIFFS {
            let sfx = if d.is_empty() { String::new() } else { format!("({})", &d[1..2]) };
            if !mh.contains_key(&format!("TreasureClassQuest{sfx}")) {
                continue;
            }
            let m = &monstats[mi];
            let r_name = m[col(&mh, &format!("TreasureClass{sfx}"))?].trim().to_string();
            let q_name = m[mh[&format!("TreasureClassQuest{sfx}")]].trim().to_string();
            if q_name.is_empty() || q_name == r_name || !t.index.contains_key(&q_name) || !t.index.contains_key(&r_name) {
                continue;
            }
            let mut target = q_name.clone();
            if keep_statues && t.has_statue(&r_name, &mut Vec::new())? && !t.has_statue(&q_name, &mut Vec::new())? {
                let wrap = format!("{q_name} SP");
                if !t.index.contains_key(&wrap) {
                    let roll = t.statue_roll(&r_name)?;
                    let mut r2 = blank_row_like(t.rows);
                    let qrow = t.rows[t.index[&q_name]].clone();
                    r2[0] = wrap.clone();
                    r2[t.th["Picks"]] = "-2".into();
                    for c in ["Unique", "Set", "Rare", "Magic"] {
                        r2[t.th[c]] = qrow[t.th[c]].clone();
                    }
                    r2[t.th["Item1"]] = q_name.clone();
                    r2[t.th["Prob1"]] = "1".into();
                    r2[t.th["Item2"]] = roll.clone();
                    r2[t.th["Prob2"]] = "1".into();
                    let anchor = if t.index[&q_name] >= t.index[&roll] { q_name.clone() } else { roll.clone() };
                    t.insert_after(&anchor, r2);
                }
                target = wrap;
            }
            let mut changed = Vec::new();
            let m = &mut monstats[mi];
            for kind in TC_KINDS {
                let c = col(&mh, &format!("{kind}{sfx}"))?;
                let v = m[c].trim().to_string();
                if !v.is_empty() && v != target {
                    changed.push(format!("{kind}{sfx} {} -> {target}", m[c]));
                    m[c] = target.clone();
                }
            }
            if !changed.is_empty() {
                log.push(format!("{}: {}", m[0], changed.join("; ")));
            }
        }
    }
    Ok(log)
}
