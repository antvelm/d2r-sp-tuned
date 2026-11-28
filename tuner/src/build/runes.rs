//! Runes part, a port of tools/runes.py (apply + floor_check).

use super::table::*;
use super::tccalc::{Calc, rows_to_tcs, RUNE_NAMES};

pub struct RuneParams {
    pub q: f64,
    pub rune_mult: i64,
    pub countess_floor: bool,
    pub countess_bonus_picks: i64,
}

pub fn preset(name: &str) -> Option<(f64, i64)> {
    match name {
        "mild" => Some((1.16, 8)),
        "sp" => Some((1.12, 12)),
        "generous" => Some((1.10, 16)),
        _ => None,
    }
}

const CLASSIC: &str = " Classic";

fn is_countess_rune(s: &str) -> bool {
    matches!(s, "Countess Rune" | "Countess Rune (N)" | "Countess Rune (H)")
}

/// Own + fall-through weights for Runes 1..17 (index 0 unused).
fn ladder(q: f64) -> Vec<(i64, Option<i64>, Option<i64>)> {
    const SCALE: f64 = 1000.0;
    const TOP: usize = 33;
    let mut w = vec![0.0f64; TOP + 1];
    for (i, x) in w.iter_mut().enumerate().skip(1) {
        *x = q.powf(-((i as f64) - 1.0));
    }
    let mut out = vec![(0, None, None)];
    let mut below = 0.0f64;
    for k in 1..=17usize {
        let (a, b) = (2 * k - 1, 2 * k);
        let own: Vec<f64> = if b > TOP { vec![w[a]] } else { vec![w[a], w[b]] };
        let f = SCALE / own[0];
        let ow: Vec<i64> = own.iter().map(|x| pyround(x * f).max(1)).collect();
        out.push((ow[0], ow.get(1).copied(), if k > 1 { Some(pyround(below * f)) } else { None }));
        below += own.iter().fold(0.0, |s, x| s + x);
    }
    out
}

fn cols(rows: &Table) -> Res<(std::collections::HashMap<String, usize>, Vec<usize>, Vec<usize>)> {
    let h = header(rows);
    let mut ic = Vec::new();
    let mut pc = Vec::new();
    for k in 1..=10 {
        ic.push(col(&h, &format!("Item{k}"))?);
        pc.push(col(&h, &format!("Prob{k}"))?);
    }
    Ok((h, ic, pc))
}

fn countess_keep_vanilla(rows: Table, bonus_picks: i64) -> Res<Table> {
    let (h, ic, pc) = cols(&rows)?;
    let picks_c = col(&h, "Picks")?;
    let first_index = |name: &str| rows.iter().position(|r| r[0] == name);
    let mut out: Table = Vec::new();
    for r in rows.iter() {
        out.push(r.clone());
        if r[0] == "Runes 12" {
            for k in 1..=12 {
                let src = first_index(&format!("Runes {k}")).ok_or("Runes tables missing")?;
                let mut c = rows[src].clone();
                c[0] = format!("Runes {k}{CLASSIC}");
                for j in 0..10 {
                    let n = c[ic[j]].trim().to_string();
                    if is_runes(&n) {
                        c[ic[j]] = n + CLASSIC;
                    }
                }
                out.push(c);
            }
        }
        if is_countess_rune(&r[0]) {
            let last = out.len() - 1;
            let top = (0..10)
                .map(|j| r[ic[j]].trim().to_string())
                .find(|n| is_runes(n))
                .ok_or("Countess rune table without a Runes entry")?;
            let mut bonus = blank_row_like(&rows);
            bonus[0] = r[0].replace("Countess Rune", "Countess Bonus Rune");
            bonus[picks_c] = bonus_picks.to_string();
            bonus[ic[0]] = top;
            bonus[pc[0]] = "1".into();
            for j in 0..10 {
                let n = out[last][ic[j]].trim().to_string();
                if is_runes(&n) {
                    out[last][ic[j]] = n + CLASSIC;
                }
            }
            if bonus_picks > 0 {
                out.push(bonus);
            }
        }
    }
    if bonus_picks > 0 {
        for r in out.iter_mut().skip(1) {
            if !r[0].starts_with("Countess") || num(&r[picks_c])? >= 0 {
                continue;
            }
            let Some(rune_tc) = (0..10).map(|j| r[ic[j]].trim().to_string()).find(|n| is_countess_rune(n)) else {
                continue;
            };
            let free = (0..10).find(|&j| r[ic[j]].trim().is_empty()).ok_or("Countess table has no free slot")?;
            r[ic[free]] = rune_tc.replace("Countess Rune", "Countess Bonus Rune");
            r[pc[free]] = "1".into();
            r[picks_c] = (num(&r[picks_c])? - 1).to_string();
        }
    }
    Ok(out)
}

pub fn apply(rows: &Table, p: &RuneParams) -> Res<Table> {
    let mut rows = rows.clone();
    if p.countess_floor {
        rows = countess_keep_vanilla(rows, p.countess_bonus_picks)?;
    }
    let (h, ic, pc) = cols(&rows)?;
    let picks_c = col(&h, "Picks")?;
    let nodrop_c = col(&h, "NoDrop")?;
    let names = name_order(&rows);
    let by_name: std::collections::HashMap<String, usize> = names.iter().cloned().collect();

    if p.q > 1.0 {
        for (k, (wa, wb, fall)) in ladder(p.q).into_iter().enumerate().skip(1) {
            let Some(&ri) = by_name.get(&format!("Runes {k}")) else { continue };
            let r = &mut rows[ri];
            for j in 0..10 {
                let name = r[ic[j]].trim().to_string();
                if name == format!("r{:02}", 2 * k - 1) {
                    r[pc[j]] = wa.to_string();
                } else if name == format!("r{:02}", 2 * k) && wb.is_some() {
                    r[pc[j]] = wb.unwrap().to_string();
                } else if is_runes(&name) {
                    r[pc[j]] = fall.map(|f| f.to_string()).unwrap_or_else(|| "None".into());
                }
            }
        }
    }

    if p.rune_mult > 1 {
        let mut growth: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
        for (name, ri) in &names {
            if !name.contains(" Good") {
                continue;
            }
            let r = &mut rows[*ri];
            let (mut old, mut new) = (0i64, 0i64);
            for j in 0..10 {
                if r[pc[j]].trim().is_empty() {
                    continue;
                }
                let mut w = num(&r[pc[j]])?;
                old += w;
                if is_runes(r[ic[j]].trim()) {
                    w *= p.rune_mult;
                    r[pc[j]] = w.to_string();
                }
                new += w;
            }
            if new != old {
                growth.insert(name.clone(), new as f64 / old as f64);
            }
        }
        for (_, ri) in &names {
            let r = &mut rows[*ri];
            if num(&r[picks_c])? <= 0 {
                continue;
            }
            let hits: Vec<usize> = (0..10)
                .filter(|&j| growth.contains_key(r[ic[j]].trim()) && !r[pc[j]].trim().is_empty())
                .collect();
            if hits.is_empty() {
                continue;
            }
            for j in 0..10 {
                if !r[pc[j]].trim().is_empty() {
                    r[pc[j]] = (num(&r[pc[j]])? * 10).to_string();
                }
            }
            let nd = num(&r[nodrop_c])? * 10;
            let mut added = 0i64;
            for j in hits {
                let w = num(&r[pc[j]])?;
                let nw = pyround(w as f64 * growth[r[ic[j]].trim()]);
                added += nw - w;
                r[pc[j]] = nw.to_string();
            }
            if nd != 0 {
                r[nodrop_c] = (nd - added).max(0).to_string();
            }
        }
    }
    Ok(rows)
}

/// Number of (players, tc, rune) where a rune got rarer than vanilla.
pub fn floor_check(vanilla: &Table, new: &Table) -> Res<usize> {
    let (tv, tn) = (rows_to_tcs(vanilla)?, rows_to_tcs(new)?);
    let mut fails = 0;
    for pl in [1, 8] {
        let mut cv = Calc::new(&tv, pl);
        let mut cn = Calc::new(&tn, pl);
        for t in tv.order.iter() {
            if is_runes(t) || !tn.map.contains_key(t) {
                continue;
            }
            let va = cv.runes(t);
            let vb = cn.runes(t);
            for i in 1..RUNE_NAMES.len() {
                if va[i] > 1e-12 && vb[i] < va[i] * 0.999 {
                    fails += 1;
                }
            }
        }
    }
    Ok(fails)
}
