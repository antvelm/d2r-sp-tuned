//! D2R .txt tables, read and written exactly like tools/tables.py:
//! raw tab-separated lines (CRLF, latin-1), no unquoting, so untouched cells
//! are written back byte-for-byte.

use std::collections::HashMap;
use std::path::Path;

pub type Row = Vec<String>;
pub type Table = Vec<Row>;
pub type Res<T> = Result<T, String>;

pub fn read_table(path: &Path) -> Res<Table> {
    let bytes = std::fs::read(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    let text: String = bytes.iter().map(|&b| b as char).collect(); // latin-1
    let mut lines: Vec<&str> = text.split("\r\n").collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    if lines.is_empty() {
        return Err(format!("{} is empty", path.display()));
    }
    let mut rows: Table = lines.iter().map(|l| l.split('\t').map(str::to_string).collect()).collect();
    let width = rows[0].len();
    for r in rows.iter_mut().skip(1) {
        while r.len() < width {
            r.push(String::new());
        }
    }
    Ok(rows)
}

pub fn write_table(rows: &Table, path: &Path) -> Res<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("can't create {}: {e}", d.display()))?;
    }
    let mut out: Vec<u8> = Vec::new();
    for r in rows {
        for (i, c) in r.iter().enumerate() {
            if i > 0 {
                out.push(b'\t');
            }
            for ch in c.chars() {
                let v = ch as u32;
                if v > 255 {
                    return Err(format!("{}: character {ch:?} is not latin-1", path.display()));
                }
                out.push(v as u8);
            }
        }
        out.extend_from_slice(b"\r\n");
    }
    std::fs::write(path, out).map_err(|e| format!("can't write {}: {e}", path.display()))
}

/// Column name -> index. Like a Python dict comprehension, a repeated name keeps the last index.
pub fn header(rows: &Table) -> HashMap<String, usize> {
    rows[0].iter().enumerate().map(|(i, h)| (h.clone(), i)).collect()
}

pub fn col(h: &HashMap<String, usize>, name: &str) -> Res<usize> {
    h.get(name).copied().ok_or_else(|| format!("column {name:?} not found"))
}

/// Python's `int(s or 0)`.
pub fn num(s: &str) -> Res<i64> {
    if s.is_empty() {
        return Ok(0);
    }
    s.trim().parse::<i64>().map_err(|_| format!("not a number: {s:?}"))
}

/// Python's `round()` for floats: half to even.
pub fn pyround(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// `str.strip().strip('"')`
pub fn unquote(s: &str) -> &str {
    s.trim().trim_matches('"')
}

/// Empty row with the *eol end marker set the way vanilla rows have it.
pub fn blank_row_like(rows: &Table) -> Row {
    let mut r = vec![String::new(); rows[0].len()];
    if rows[0].last().map(String::as_str) == Some("*eol") {
        *r.last_mut().unwrap() = "0".into();
    }
    r
}

/// Name -> row index for rows with a name; a repeated name keeps the last row (Python dict).
pub fn name_index(rows: &Table) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for (i, r) in rows.iter().enumerate().skip(1) {
        if !r.is_empty() && !r[0].is_empty() {
            m.insert(r[0].clone(), i);
        }
    }
    m
}

/// Unique names in order of first appearance, each with its (last) row index.
pub fn name_order(rows: &Table) -> Vec<(String, usize)> {
    let idx = name_index(rows);
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for r in rows.iter().skip(1) {
        if !r.is_empty() && !r[0].is_empty() && seen.insert(r[0].clone()) {
            out.push((r[0].clone(), idx[&r[0]]));
        }
    }
    out
}

/// Line ending Python's text-mode writes use on this platform.
pub const NL: &str = if cfg!(windows) { "\r\n" } else { "\n" };

pub fn write_modinfo(mpq_dir: &Path, name: &str, savepath: &str) -> Res<()> {
    std::fs::create_dir_all(mpq_dir).map_err(|e| e.to_string())?;
    // json.dump(..., indent=2): ensure_ascii, no trailing newline
    let text = format!("{{{NL}  \"name\": {},{NL}  \"savepath\": {}{NL}}}", json_str(name), json_str(savepath));
    std::fs::write(mpq_dir.join("modinfo.json"), text).map_err(|e| e.to_string())
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '\u{8}' => o.push_str("\\b"),
            '\u{c}' => o.push_str("\\f"),
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    o.push_str(&format!("\\u{:04x}", u));
                }
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// ------------------------------------------------------------ game version
pub const VERSION_FILE: &str = "game-version.txt";

/// Installed game version from <game_dir>/.build.info (e.g. "3.4.95032").
pub fn game_version(game_dir: &Path) -> Option<String> {
    let bytes = std::fs::read(game_dir.join(".build.info")).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text
        .split_inclusive('\n')
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.trim_end_matches(['\r', '\n']))
        .collect();
    let first = lines.first()?;
    let cols: Vec<&str> = first.split('|').map(|c| c.split('!').next().unwrap_or("")).collect();
    let mut rows: Vec<HashMap<&str, &str>> =
        lines[1..].iter().map(|l| cols.iter().copied().zip(l.split('|')).collect()).collect();
    rows.sort_by_key(|r| r.get("Active").copied() != Some("1")); // stable: active install first
    rows.iter().find_map(|r| r.get("Version").filter(|v| !v.is_empty()).map(|v| v.to_string()))
}

pub fn read_version(folder: &Path) -> Option<String> {
    let t = std::fs::read_to_string(folder.join(VERSION_FILE)).ok()?;
    let t = t.trim();
    (!t.is_empty()).then(|| t.to_string())
}

pub fn write_version(folder: &Path, version: &str) -> Res<()> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(VERSION_FILE), format!("{version}{NL}")).map_err(|e| e.to_string())
}

/// `^Runes (\d+)$`
pub fn is_runes(s: &str) -> bool {
    s.strip_prefix("Runes ").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}
