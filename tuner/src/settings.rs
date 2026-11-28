//! settings.toml read/write with toml_edit, so comments and layout survive every save.

use crate::schema::{self, Field, Kind, PVal};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Table, Value};

const BACKUPS_KEPT: usize = 5;

pub struct Settings {
    pub path: PathBuf,
    pub doc: DocumentMut,
    saved: String,
    /// Keep the file's line endings (settings.toml is CRLF on Windows checkouts).
    crlf: bool,
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
        let doc: DocumentMut = text.parse().map_err(|e| format!("{} is not valid TOML: {e}", path.display()))?;
        // Compare against toml_edit's own rendering (it writes LF), so CRLF files don't look changed.
        let saved = doc.to_string();
        let crlf = text.contains("\r\n");
        Ok(Self { path: path.to_path_buf(), doc, saved, crlf })
    }

    pub fn dirty(&self) -> bool {
        self.doc.to_string() != self.saved
    }

    /// Writes settings.toml, keeping the previous version in .tuner-backups/.
    pub fn save(&mut self) -> Result<(), String> {
        let text = self.doc.to_string();
        if text == self.saved {
            return Ok(());
        }
        if let Err(e) = self.backup() {
            return Err(format!("backup failed, nothing saved: {e}"));
        }
        let lf = text.replace("\r\n", "\n");
        let out = if self.crlf { lf.replace('\n', "\r\n") } else { lf };
        std::fs::write(&self.path, out).map_err(|e| format!("can't write {}: {e}", self.path.display()))?;
        self.saved = text;
        Ok(())
    }

    pub fn reload(&mut self) -> Result<(), String> {
        *self = Self::load(&self.path)?;
        Ok(())
    }

    fn backup_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).join(".tuner-backups")
    }

    fn backup(&self) -> std::io::Result<()> {
        if !self.path.exists() {
            return Ok(());
        }
        let dir = self.backup_dir();
        std::fs::create_dir_all(&dir)?;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        std::fs::copy(&self.path, dir.join(format!("settings-{ts}.toml")))?;
        let mut all = backups_in(&dir);
        while all.len() > BACKUPS_KEPT {
            let _ = std::fs::remove_file(all.remove(0));
        }
        Ok(())
    }

    pub fn backup_count(&self) -> usize {
        backups_in(&self.backup_dir()).len()
    }

    /// Loads the newest backup into the editor (not saved until you save).
    pub fn restore_latest_backup(&mut self) -> Result<(), String> {
        let all = backups_in(&self.backup_dir());
        let Some(last) = all.last() else { return Err("no backups yet".into()) };
        let text = std::fs::read_to_string(last).map_err(|e| e.to_string())?;
        self.doc = text.parse().map_err(|e| format!("backup is not valid TOML: {e}"))?;
        Ok(())
    }

    // ------------------------------------------------------------------ values
    fn item(&self, section: &str, key: &str) -> Option<&Item> {
        if section.is_empty() {
            self.doc.get(key)
        } else {
            self.doc.get(section)?.get(key)
        }
    }

    pub fn get_bool(&self, f: &Field) -> bool {
        let d = match f.kind {
            Kind::Bool { default } => default,
            _ => false,
        };
        self.item(f.section, f.key).and_then(|i| i.as_bool()).unwrap_or(d)
    }

    pub fn get_int(&self, f: &Field) -> i64 {
        let d = match f.kind {
            Kind::Int { default, .. } => default,
            _ => 0,
        };
        self.item(f.section, f.key)
            .and_then(|i| i.as_integer().or_else(|| i.as_float().map(|x| x.round() as i64)))
            .unwrap_or(d)
    }

    pub fn get_float(&self, f: &Field) -> f64 {
        let d = match f.kind {
            Kind::Float { default, .. } => default,
            _ => 0.0,
        };
        self.item(f.section, f.key)
            .and_then(|i| i.as_float().or_else(|| i.as_integer().map(|x| x as f64)))
            .unwrap_or(d)
    }

    pub fn get_str(&self, f: &Field) -> String {
        let d = match f.kind {
            Kind::Text { default } => default,
            Kind::Choice { default, .. } => default,
            _ => "",
        };
        self.item(f.section, f.key).and_then(|i| i.as_str()).unwrap_or(d).to_string()
    }

    pub fn get_list(&self, section: &str, key: &str) -> Vec<String> {
        self.item(section, key)
            .and_then(|i| i.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default()
    }

    pub fn preset(&self, section: &str) -> String {
        self.get_str(schema::field(section, "preset"))
    }

    /// Sets a value, keeping the old value's inline comment and spacing.
    pub fn set(&mut self, section: &str, key: &str, v: impl Into<Value>) {
        let mut v: Value = v.into();
        let table: &mut Table = if section.is_empty() {
            self.doc.as_table_mut()
        } else {
            let entry = self.doc.entry(section).or_insert(toml_edit::table());
            match entry.as_table_mut() {
                Some(t) => t,
                None => return,
            }
        };
        match table.get_mut(key).and_then(|i| i.as_value_mut()) {
            Some(old) => {
                *v.decor_mut() = old.decor().clone();
                *old = v;
            }
            None => {
                table.insert(key, Item::Value(v));
            }
        }
    }

    pub fn set_pval(&mut self, section: &str, key: &str, v: PVal) {
        match v {
            PVal::B(b) => self.set(section, key, b),
            PVal::I(i) => self.set(section, key, i),
            PVal::F(x) => self.set(section, key, x),
        }
    }

    pub fn set_list(&mut self, section: &str, key: &str, items: &[String]) {
        let mut arr = toml_edit::Array::new();
        for s in items {
            arr.push(s.as_str());
        }
        self.set(section, key, arr);
    }

    /// Switches a part to "custom", first copying the current preset's numbers
    /// into the custom fields so editing starts from what you had.
    pub fn make_custom(&mut self, section: &str) {
        let preset = self.preset(section);
        if preset == "custom" {
            return;
        }
        for f in schema::FIELDS.iter().filter(|f| f.section == section && f.custom_only) {
            if let Some(v) = schema::preset_value(section, &preset, f.key) {
                self.set_pval(section, f.key, v);
            }
        }
        self.set(section, "preset", "custom");
    }

    pub fn apply_builtin(&mut self, p: &schema::BuiltinProfile) {
        for (s, k, v) in p.values {
            self.set_pval(s, k, *v);
        }
        for (s, preset) in p.presets {
            self.set(s, "preset", *preset);
        }
    }

    // ---------------------------------------------------------------- profiles
    /// The part sections only (no game folder), so a profile works on PC and Deck alike.
    pub fn profile_text(&self) -> String {
        let mut out = DocumentMut::new();
        for (section, _) in schema::PARTS {
            let Some(src) = self.doc.get(section).and_then(|i| i.as_table()) else { continue };
            let mut t = Table::new();
            for (k, item) in src.iter() {
                if let Some(v) = item.as_value() {
                    let mut v = v.clone();
                    v.decor_mut().clear();
                    t.insert(k, Item::Value(v));
                }
            }
            out.insert(section, Item::Table(t));
        }
        format!("# SPTuned tuner profile\n{out}")
    }

    pub fn apply_profile_text(&mut self, text: &str) -> Result<(), String> {
        let p: DocumentMut = text.parse().map_err(|e| format!("profile is not valid TOML: {e}"))?;
        for (section, _) in schema::PARTS {
            let Some(t) = p.get(section).and_then(|i| i.as_table()) else { continue };
            for (k, item) in t.iter() {
                if let Some(v) = item.as_value() {
                    let mut v = v.clone();
                    v.decor_mut().clear();
                    self.set(section, k, v);
                }
            }
        }
        Ok(())
    }
}

fn backups_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("settings-") && n.ends_with(".toml"))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

pub fn profiles_dir(root: &Path) -> PathBuf {
    root.join("profiles")
}

pub fn list_profiles(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(profiles_dir(root))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    (p.extension()? == "toml").then(|| p.file_stem()?.to_str().map(str::to_string))?
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|s| s.to_lowercase());
    v
}

pub fn safe_profile_name(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let s = s.trim().to_string();
    if s.is_empty() { "My profile".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "game_dir = \"C:/x\"\n\n[runes]\nenabled = true\npreset = \"sp\"   # mild | sp\nrune_mult = 12    # custom only\ncurve_q = 1.12\n\n[uniques]\nexclude = []          # e.g.\n";

    fn s() -> Settings {
        Settings { path: PathBuf::from("x.toml"), doc: SAMPLE.parse().unwrap(), saved: SAMPLE.into(), crlf: false }
    }

    #[test]
    fn set_keeps_comments() {
        let mut st = s();
        st.set("runes", "preset", "mild");
        let out = st.doc.to_string();
        assert!(out.contains("preset = \"mild\"   # mild | sp"), "{out}");
        assert!(st.dirty());
    }

    #[test]
    fn make_custom_copies_preset() {
        let mut st = s();
        st.set("runes", "preset", "generous");
        st.make_custom("runes");
        let out = st.doc.to_string();
        assert!(out.contains("rune_mult = 16    # custom only"), "{out}");
        assert!(out.contains("curve_q = 1.1\n"), "{out}");
        assert!(out.contains("preset = \"custom\""), "{out}");
    }

    #[test]
    fn list_roundtrip() {
        let mut st = s();
        st.set_list("uniques", "exclude", &["Stormlash".into(), "Alma Negra".into()]);
        assert_eq!(st.get_list("uniques", "exclude"), vec!["Stormlash", "Alma Negra"]);
        assert!(st.doc.to_string().contains("# e.g."));
    }

    #[test]
    fn profile_roundtrip() {
        let mut st = s();
        st.set("runes", "rune_mult", 20i64);
        let text = st.profile_text();
        assert!(!text.contains("game_dir"));
        let mut other = s();
        other.apply_profile_text(&text).unwrap();
        assert_eq!(other.get_int(schema::field("runes", "rune_mult")), 20);
        assert!(other.doc.to_string().contains("rune_mult = 20    # custom only"));
    }
}
