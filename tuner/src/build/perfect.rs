//! Perfect rolls part, port of tools/perfect.py: every item property rolls its maximum value.
//! (Port of olegbl's Perfect Drops; see the Python module for the full description.)

use super::table::*;
use std::collections::HashMap;

const EXCLUDE: [&str; 17] = [
    "randclassskill", "skill-rand", "charged",
    "att-skill", "death-skill", "gethit-skill", "hit-skill", "kill-skill", "levelup-skill",
    "dmg-fire", "dmg-ltng", "dmg-mag", "dmg-cold", "dmg-pois", "dmg-throw", "dmg-norm", "dmg-elem",
];
pub const TIERS: [&str; 3] = ["perfect", "equal", "normal"];
pub const SWITCHES: [&str; 8] = ["unique", "set", "magic_rare", "superior", "runeword", "crafted", "auto_affixes", "property_groups"];

/// Padding target per affix table (data rows), as in the original.
fn pad_target(name: &str) -> usize {
    match name {
        "automagic" => 100,
        _ => 1000, // magicprefix, magicsuffix
    }
}

#[derive(Clone, Debug)]
pub struct PerfectParams {
    /// One flag per entry of SWITCHES, same order.
    pub switches: [bool; 8],
    pub affix_tiers: String,
}

impl PerfectParams {
    pub fn on(&self, switch: &str) -> bool {
        SWITCHES.iter().position(|s| *s == switch).is_some_and(|i| self.switches[i])
    }
}

/// JS unary plus on a cell: '' -> 0, not a number -> None. (Python: float(s.strip()).)
pub fn to_num(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return Some(0.0);
    }
    py_float(s)
}

/// Python float() on an already stripped string.
fn py_float(s: &str) -> Option<f64> {
    // Python allows single underscores between digits ("1_000"); Rust's parser doesn't.
    let t: std::borrow::Cow<str> = if s.contains('_') {
        let b = s.as_bytes();
        for (i, &c) in b.iter().enumerate() {
            if c == b'_' && !(i > 0 && i + 1 < b.len() && b[i - 1].is_ascii_digit() && b[i + 1].is_ascii_digit()) {
                return None;
            }
        }
        s.replace('_', "").into()
    } else {
        s.into()
    };
    let lower = t.to_ascii_lowercase();
    let body = lower.trim_start_matches(['+', '-']);
    // Rust accepts "infinity"/"inf"/"nan" like Python; nothing else that Python rejects
    // (both take "1.", ".5", "1e3"). Reject a second sign, which Rust would too.
    if lower.len() - body.len() > 1 {
        return None;
    }
    t.parse::<f64>().ok()
}

/// Sets min = max for each (code, min, max) column triple where min < max, on the rows
/// `pick` selects. Returns cells changed.
fn max_out(rows: &mut Table, triples: &[(String, String, String)], pick: impl Fn(&Row) -> bool) -> Res<usize> {
    let h = header(rows);
    let cols = triples
        .iter()
        .map(|(c, a, b)| Ok((col(&h, c)?, col(&h, a)?, col(&h, b)?)))
        .collect::<Res<Vec<_>>>()?;
    let mut n = 0;
    for r in rows.iter_mut().skip(1) {
        if !pick(r) {
            continue;
        }
        for &(c, a, b) in &cols {
            if EXCLUDE.contains(&r[c].as_str()) {
                continue;
            }
            if let (Some(x), Some(y)) = (to_num(&r[a]), to_num(&r[b])) {
                if x < y {
                    r[a] = r[b].clone();
                    n += 1;
                }
            }
        }
    }
    Ok(n)
}

fn triples(code: &str, lo: &str, hi: &str, range: std::ops::RangeInclusive<usize>) -> Vec<(String, String, String)> {
    range
        .map(|i| (code.replace('#', &i.to_string()), lo.replace('#', &i.to_string()), hi.replace('#', &i.to_string())))
        .collect()
}

/// Affix rows that spawn on several item types -> one spawnable row per type, appended.
/// Returns the index of the first appended row.
fn split_affixes(rows: &mut Table, pad_to: usize) -> Res<usize> {
    let h = header(rows);
    let itypes = (1..8).map(|i| col(&h, &format!("itype{i}"))).collect::<Res<Vec<_>>>()?;
    let sp = col(&h, "spawnable")?;
    let mut pad = blank_row_like(rows);
    pad[col(&h, "multiply")?] = "0".into();
    while (rows.len() as i64) - 1 < pad_to as i64 - 1 {
        rows.push(pad.clone());
    }
    let first_new = rows.len();
    for i in 1..first_new {
        let types: Vec<String> = itypes.iter().map(|&c| rows[i][c].clone()).filter(|t| !t.is_empty()).collect();
        if rows[i][sp] != "1" || types.len() <= 1 {
            continue;
        }
        rows[i][sp] = "0".into();
        for t in types {
            let mut new = rows[i].clone();
            new[sp] = "1".into();
            for (k, &c) in itypes.iter().enumerate() {
                new[c] = if k == 0 { t.clone() } else { String::new() };
            }
            rows.push(new);
        }
    }
    Ok(first_new)
}

/// Caps each tier's maxlevel just below the next higher tier of the same affix (same group,
/// first item type and mods). `real` = indexes of non-padding rows. A tier that can spawn on
/// rares only ends where the next rare tier starts. Returns rows capped.
fn perfect_tiers(rows: &mut Table, real: &[usize]) -> Res<usize> {
    let h = header(rows);
    let (lv, mx, sp, fr) = (col(&h, "level")?, col(&h, "maxlevel")?, col(&h, "spawnable")?, col(&h, "frequency")?);
    let ra = col(&h, "rare")?;
    let key_cols = ["group", "itype1", "mod1code", "mod2code", "mod3code", "mod1param", "mod2param", "mod3param"]
        .iter()
        .map(|c| col(&h, c))
        .collect::<Res<Vec<_>>>()?;
    let mut groups: HashMap<Vec<String>, Vec<(i64, usize, bool)>> = HashMap::new();
    for &i in real {
        let r = &rows[i];
        let lvl = to_num(&r[lv]);
        let f = r[fr].trim();
        if r[sp] != "1" || f.is_empty() || f == "0" || r[lv].trim().is_empty() {
            continue;
        }
        let Some(lvl) = lvl else { continue };
        if !lvl.is_finite() {
            return Err(format!("affix level {:?} is not a finite number", r[lv]));
        }
        groups.entry(key_cols.iter().map(|&c| r[c].clone()).collect()).or_default().push((lvl.trunc() as i64, i, r[ra] == "1"));
    }
    let mut capped = 0;
    for tiers in groups.values() {
        for &(lvl, i, rare) in tiers {
            let nxt = tiers.iter().filter(|&&(t, _, r)| t > lvl && (r || !rare)).map(|t| t.0).min();
            let Some(nxt) = nxt else { continue };
            let cap = nxt - 1;
            let cell = &rows[i][mx];
            let old = to_num(cell);
            if cell.trim().is_empty() || old.is_none_or(|o| o > cap as f64) {
                // never lengthen a tier
                rows[i][mx] = cap.to_string();
                capped += 1;
            }
        }
    }
    Ok(capped)
}

/// automagic / magicprefix / magicsuffix: max values, then the tier rule.
fn affix_table(rows: &mut Table, name: &str, tiers: &str) -> Res<String> {
    let h = header(rows);
    let mut added = 0;
    let mut real: Vec<usize> = (1..rows.len()).collect();
    if tiers == "perfect" {
        let before = rows.len();
        let first_new = split_affixes(rows, pad_target(name))?;
        added = rows.len() - first_new;
        real = (1..rows.len()).filter(|&i| i < before || i >= first_new).collect();
    }
    let n = max_out(rows, &triples("mod#code", "mod#min", "mod#max", 1..=3), |_| true)?;
    let mut line = format!("{name}: {n} ranges maxed");
    if tiers == "equal" {
        let f = col(&h, "frequency")?;
        for &i in &real {
            if !rows[i][f].is_empty() && rows[i][f] != "0" {
                rows[i][f] = "1".into();
            }
        }
        line.push_str(", all tiers equally likely");
    } else if tiers == "perfect" {
        let capped = perfect_tiers(rows, &real)?;
        line.push_str(&format!(", {added} per-type affix rows added, {capped} lower tiers capped"));
    }
    Ok(line)
}

fn table<'a>(tables: &'a mut [(&'static str, Table)], name: &str) -> Res<&'a mut Table> {
    tables.iter_mut().find(|(n, _)| *n == name).map(|(_, t)| t).ok_or_else(|| format!("perfect: table {name} not loaded"))
}

/// Mutates the given tables in place. `tables`: name -> rows for every table the enabled
/// switches need (see `needed`). Returns change lines.
pub fn apply(tables: &mut [(&'static str, Table)], p: &PerfectParams) -> Res<Vec<String>> {
    let tiers = p.affix_tiers.as_str();
    let mut log = Vec::new();
    if p.on("unique") {
        let n = max_out(table(tables, "uniqueitems")?, &triples("prop#", "min#", "max#", 1..=12), |_| true)?;
        log.push(format!("uniqueitems: {n} ranges maxed"));
    }
    if p.on("set") {
        let mut tr = triples("prop#", "min#", "max#", 1..=9);
        for i in 1..=5 {
            for x in ["a", "b"] {
                tr.push((format!("aprop{i}{x}"), format!("amin{i}{x}"), format!("amax{i}{x}")));
            }
        }
        let n = max_out(table(tables, "setitems")?, &tr, |_| true)?;
        log.push(format!("setitems: {n} ranges maxed"));
    }
    if p.on("magic_rare") {
        for t in ["magicprefix", "magicsuffix"] {
            log.push(affix_table(table(tables, t)?, t, tiers)?);
        }
    }
    if p.on("auto_affixes") {
        log.push(affix_table(table(tables, "automagic")?, "automagic", tiers)?);
    }
    if p.on("superior") {
        let q = table(tables, "qualityitems")?;
        let h = header(q);
        let cols = [(col(&h, "mod1min")?, col(&h, "mod1max")?), (col(&h, "mod2min")?, col(&h, "mod2max")?)];
        for r in q.iter_mut().skip(1) {
            for &(lo, hi) in &cols {
                r[lo] = r[hi].clone();
            }
        }
        log.push(format!("qualityitems: {} superior mods at max", q.len() - 1));
    }
    if p.on("runeword") {
        let n = max_out(table(tables, "runes")?, &triples("T1Code#", "T1Min#", "T1Max#", 1..=7), |_| true)?;
        log.push(format!("runes: {n} runeword ranges maxed"));
    }
    if p.on("crafted") {
        let cm = table(tables, "cubemain")?;
        let out = col(&header(cm), "output")?;
        let is_craft = move |r: &Row| r[out] == "\"usetype,crf\"";
        let crafts = cm.iter().skip(1).filter(|r| is_craft(r)).count();
        let n = max_out(cm, &triples("mod #", "mod # min", "mod # max", 1..=5), is_craft)?;
        log.push(format!("cubemain: {n} crafted ranges maxed ({crafts} recipes)"));
    }
    if p.on("property_groups") {
        let n = max_out(table(tables, "propertygroups")?, &triples("Prop#", "ModMin#", "ModMax#", 1..=8), |_| true)?;
        log.push(format!("propertygroups: {n} ranges maxed"));
    }
    Ok(log)
}

/// Table names the enabled switches read and write.
pub fn needed(p: &PerfectParams) -> Vec<&'static str> {
    let mut out = Vec::new();
    for s in SWITCHES {
        if !p.on(s) {
            continue;
        }
        out.extend_from_slice(match s {
            "unique" => &["uniqueitems"][..],
            "set" => &["setitems"],
            "magic_rare" => &["magicprefix", "magicsuffix"],
            "superior" => &["qualityitems"],
            "runeword" => &["runes"],
            "crafted" => &["cubemain"],
            "auto_affixes" => &["automagic"],
            _ => &["propertygroups"],
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(rows: &[&str]) -> Table {
        rows.iter().map(|l| l.split('\t').map(str::to_string).collect()).collect()
    }

    #[test]
    fn to_num_like_js_plus() {
        assert_eq!(to_num(""), Some(0.0));
        assert_eq!(to_num("  "), Some(0.0));
        assert_eq!(to_num(" 12 "), Some(12.0));
        assert_eq!(to_num("-3.5"), Some(-3.5));
        assert_eq!(to_num("1_000"), Some(1000.0));
        assert_eq!(to_num("1__0"), None);
        assert_eq!(to_num("+-1"), None);
        assert_eq!(to_num("abc"), None);
    }

    #[test]
    fn max_out_skips_excluded_and_text() {
        let mut rows = t(&["prop1\tmin1\tmax1", "str\t5\t10", "charged\t1\t5", "res-all\tx\t9", "ac\t\t4", "dmg%\t7\t3"]);
        let n = max_out(&mut rows, &triples("prop#", "min#", "max#", 1..=1), |_| true).unwrap();
        assert_eq!(n, 2);
        assert_eq!(rows[1][1], "10");
        assert_eq!(rows[2][1], "1");
        assert_eq!(rows[3][1], "x");
        assert_eq!(rows[4][1], "4");
        assert_eq!(rows[5][1], "7");
    }

    #[test]
    fn split_and_cap_tiers() {
        let hdr = "Name\tspawnable\tlevel\tmaxlevel\tfrequency\tgroup\titype1\titype2\titype3\titype4\titype5\titype6\titype7\tmod1code\tmod1param\tmod1min\tmod1max\tmod2code\tmod2param\tmod2min\tmod2max\tmod3code\tmod3param\tmod3min\tmod3max\tmultiply\trare\t*eol";
        let mut rows = t(&[
            hdr,
            "Sturdy\t1\t1\t\t3\t1\tarmo\t\t\t\t\t\t\tac%\t\t10\t20\t\t\t\t\t\t\t\t\t\t1\t0",
            "Strong\t1\t10\t\t3\t1\tarmo\t\t\t\t\t\t\tac%\t\t21\t30\t\t\t\t\t\t\t\t\t\t1\t0",
            "Glorious\t1\t30\t50\t3\t1\tarmo\tweap\t\t\t\t\t\tac%\t\t31\t40\t\t\t\t\t\t\t\t\t\t1\t0",
            "Shiny\t1\t20\t\t3\t1\tarmo\t\t\t\t\t\t\tac%\t\t25\t28\t\t\t\t\t\t\t\t\t\t0\t0",
        ]);
        let line = affix_table(&mut rows, "automagic", "perfect").unwrap();
        // padded to 99 data rows, then Glorious split into armo + weap copies
        assert_eq!(rows.len(), 100 + 2);
        assert_eq!(rows[50][25], "0"); // padding: multiply 0
        assert_eq!(rows[50][27], "0"); // *eol
        assert_eq!(rows[3][1], "0");
        assert_eq!((rows[100][6].as_str(), rows[100][7].as_str()), ("armo", ""));
        assert_eq!((rows[101][6].as_str(), rows[101][1].as_str()), ("weap", "1"));
        assert_eq!(rows[1][3], "9");
        // rare tier: the magic-only Shiny (20) doesn't end it, the next rare tier (30) does
        assert_eq!(rows[2][3], "29");
        assert_eq!(rows[4][3], "29");
        assert_eq!(rows[100][3], "50");
        assert_eq!(line, "automagic: 6 ranges maxed, 2 per-type affix rows added, 3 lower tiers capped");
    }
}
