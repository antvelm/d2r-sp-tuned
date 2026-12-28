//! Rune and gem upgrades on the shared stash, without the Horadric Cube.
//!
//! Works on the stacked runes/gems page (3.x "advanced stash" tab) of the shared
//! stash file only; character files are never touched. Costs are the vanilla cube
//! recipes. Every write is guarded: D2R must be closed, the file must survive a
//! byte-for-byte read/write round trip, the result is parsed back and compared
//! before it replaces the original, and the old file is backed up first.

use crate::runner;
use d2s::{D2StashSave, Item, ItemCode, ItemFlags, StashTabType};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const RUNES: [&str; 33] = [
    "El", "Eld", "Tir", "Nef", "Eth", "Ith", "Tal", "Ral", "Ort", "Thul", "Amn", "Sol", "Shael", "Dol", "Hel", "Io",
    "Lum", "Ko", "Fal", "Lem", "Pul", "Um", "Mal", "Ist", "Gul", "Vex", "Ohm", "Lo", "Sur", "Ber", "Jah", "Cham", "Zod",
];
/// Gem needed to upgrade rune r10 (Thul), r11, ... r32 (Cham); lower runes need none.
const RUNE_GEMS: [&str; 23] = [
    "gcy", "gcv", "gcb", "gcr", "gcg", "gcw", "gfy", "gfv", "gfb", "gfr", "gfg", "gfw", "gsy", "gsv", "gsb", "gsr",
    "gsg", "gsw", "gly", "gzv", "glb", "glr", "glg",
];
/// Chipped, flawed, normal, flawless, perfect.
const GEMS: [(&str, [&str; 5]); 7] = [
    ("Amethyst", ["gcv", "gfv", "gsv", "gzv", "gpv"]),
    ("Topaz", ["gcy", "gfy", "gsy", "gly", "gpy"]),
    ("Sapphire", ["gcb", "gfb", "gsb", "glb", "gpb"]),
    ("Emerald", ["gcg", "gfg", "gsg", "glg", "gpg"]),
    ("Ruby", ["gcr", "gfr", "gsr", "glr", "gpr"]),
    ("Diamond", ["gcw", "gfw", "gsw", "glw", "gpw"]),
    ("Skull", ["skc", "skf", "sku", "skl", "skz"]),
];
const GRADES: [&str; 5] = ["Chipped ", "Flawed ", "", "Flawless ", "Perfect "];
/// Highest stack this tool will create.
pub const MAX_STACK: u32 = 99;
const BACKUPS_KEPT: usize = 20;

/// A rune (index 0..33) or a gem (kind, grade).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stone {
    Gem(u8, u8),
    Rune(u8),
}

impl Stone {
    pub fn from_code(code: &str) -> Option<Stone> {
        if let Some(n) = code.strip_prefix('r').and_then(|n| n.parse::<u8>().ok()) {
            return (code.len() == 3 && (1..=33).contains(&n)).then(|| Stone::Rune(n - 1));
        }
        GEMS.iter().enumerate().find_map(|(k, (_, codes))| {
            codes.iter().position(|c| *c == code).map(|g| Stone::Gem(k as u8, g as u8))
        })
    }

    pub fn code(self) -> String {
        match self {
            Stone::Rune(i) => format!("r{:02}", i + 1),
            Stone::Gem(k, g) => GEMS[k as usize].1[g as usize].to_string(),
        }
    }

    pub fn name(self) -> String {
        match self {
            Stone::Rune(i) => RUNES[i as usize].to_string(),
            Stone::Gem(k, g) => format!("{}{}", GRADES[g as usize], GEMS[k as usize].0),
        }
    }

    /// The game's own icon, below data/hd/global/ui/items/misc/ (extracted from the user's install).
    pub fn icon_path(self) -> String {
        match self {
            Stone::Rune(i) => format!("rune/{}_rune.sprite", RUNES[i as usize].to_lowercase()),
            // "saphire" is how the game spells the file
            Stone::Gem(..) => format!("gem/{}.sprite", self.name().to_lowercase().replace(' ', "_").replace("sapphire", "saphire")),
        }
    }

    /// The next lower stone, how many of it one of these takes, and the gem that goes with it.
    pub fn recipe(self) -> Option<(Stone, u32, Option<Stone>)> {
        match self {
            Stone::Rune(0) | Stone::Gem(_, 0) => None,
            Stone::Rune(i) => {
                let from = i - 1; // 0-based: Thul is 9, Pul is 20
                let gem = (from >= 9).then(|| Stone::from_code(RUNE_GEMS[from as usize - 9]).unwrap());
                Some((Stone::Rune(from), if from >= 20 { 2 } else { 3 }, gem))
            }
            Stone::Gem(k, g) => Some((Stone::Gem(k, g - 1), 3, None)),
        }
    }

    /// What one of these turns into when it is downgraded: the next lower rune. Not for El and gems.
    pub fn downgrade(self) -> Option<Stone> {
        match self {
            Stone::Rune(i) if i > 0 => Some(Stone::Rune(i - 1)),
            _ => None,
        }
    }

    /// Highest first: every rune, then every gem that can be made.
    pub fn targets() -> (Vec<Stone>, Vec<Stone>) {
        let runes = (1..33).rev().map(Stone::Rune).collect();
        let gems = (0..GEMS.len() as u8).flat_map(|k| (1..5).rev().map(move |g| Stone::Gem(k, g))).collect();
        (runes, gems)
    }
}

pub type Stock = BTreeMap<Stone, u32>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Taken out of the stash.
    pub uses: Vec<(Stone, u32)>,
    /// Not enough in the stash, even counting everything that could be combined.
    pub short: bool,
    /// Cube transmutes this replaces.
    pub steps: u64,
}

/// How to make `n` of `target` from `stock`, making the parts that are missing from lower
/// runes and gems. The target's own stack is never used up.
pub fn plan(stock: &Stock, target: Stone, n: u32) -> Plan {
    let have = |s: Stone| stock.get(&s).copied().unwrap_or(0) as u64;
    let mut need: BTreeMap<Stone, u64> = BTreeMap::new();
    let mut out = Plan::default();
    need.insert(target, n as u64);
    // Runes sort above gems and higher above lower, so taking the largest first means all
    // demand for a stone is known when it is handled.
    while let Some((s, want)) = need.pop_last() {
        let take = if s == target { 0 } else { want.min(have(s)) };
        if take > 0 {
            out.uses.push((s, take as u32));
        }
        let make = want - take;
        if make == 0 {
            continue;
        }
        match s.recipe() {
            Some((lower, k, gem)) => {
                out.steps += make;
                *need.entry(lower).or_default() += make * k as u64;
                if let Some(g) = gem {
                    *need.entry(g).or_default() += make;
                }
            }
            None => out.short = true, // out of the lowest rune or gem
        }
    }
    out
}

/// How many of `target` can be made (without passing the stack limit).
pub fn max_makeable(stock: &Stock, target: Stone) -> u32 {
    let room = MAX_STACK.saturating_sub(stock.get(&target).copied().unwrap_or(0));
    (1..=room).take_while(|n| !plan(stock, target, *n).short).last().unwrap_or(0)
}

pub fn list(v: &[(Stone, u32)]) -> String {
    v.iter().map(|(s, n)| format!("{n}x {}", s.name())).collect::<Vec<_>>().join(", ")
}

/// Width, height and RGBA pixels of a D2R .sprite (SpA1, one raw frame after a 40-byte header).
pub fn decode_sprite(d: &[u8]) -> Option<(usize, usize, &[u8])> {
    let u32_at = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize);
    let (w, h) = (u32_at(8)?, u32_at(12)?);
    if d.get(..4)? != b"SpA1" || d.get(4..6)? != [31, 0] || !(1..=1024).contains(&w) || !(1..=1024).contains(&h) {
        return None;
    }
    Some((w, h, d.get(40..40 + w * h * 4)?))
}

// ------------------------------------------------------------------ stash file
fn parse(bytes: &[u8]) -> Result<D2StashSave, String> {
    let save = D2StashSave::from_bytes(bytes).map_err(|e| format!("can't read the shared stash: {e}"))?;
    let again = save.to_bytes().map_err(|e| format!("can't read the shared stash: {e}"))?;
    if again != bytes {
        return Err("this shared stash has data the tuner doesn't fully understand, so it won't touch it".into());
    }
    Ok(save)
}

/// Index of the stacked runes/gems page.
fn stack_tab(save: &D2StashSave) -> Result<usize, String> {
    let mut tabs = save.0.iter().enumerate().filter(|(_, t)| t.tab_type == StashTabType::AdvancedStash);
    match (tabs.next(), tabs.next()) {
        (Some((i, t)), None) if !t.is_withdraw_only() => Ok(i),
        (None, _) => Err("this shared stash has no stacked runes/gems page yet: put a rune there in the game first".into()),
        _ => Err("unexpected runes/gems pages in this shared stash, so the tuner won't touch it".into()),
    }
}

fn stone_of(it: &Item) -> Option<Stone> {
    it.advanced_stash_stack_size?;
    Stone::from_code(&it.code_string())
}

fn count(items: &[Item]) -> Stock {
    let mut st = Stock::new();
    for it in items {
        if let (Some(s), Some(n)) = (stone_of(it), it.advanced_stash_stack_size) {
            *st.entry(s).or_default() += n as u32;
        }
    }
    st.retain(|_, n| *n > 0);
    st
}

pub fn read_stock(bytes: &[u8]) -> Result<Stock, String> {
    let save = parse(bytes)?;
    let tab = stack_tab(&save)?;
    Ok(count(&save.0[tab].items))
}

/// Everything stacked on that page by item code: runes, gems, keys, essences...
pub fn read_counts(bytes: &[u8]) -> Result<BTreeMap<String, u32>, String> {
    let save = parse(bytes)?;
    let mut out = BTreeMap::new();
    for it in &save.0[stack_tab(&save)?].items.0 {
        if let Some(n) = it.advanced_stash_stack_size {
            *out.entry(it.code_string()).or_default() += n as u32;
        }
    }
    Ok(out)
}

/// The stash file with `n` of `target` made from the parts in it.
fn upgraded(bytes: &[u8], target: Stone, n: u32) -> Result<(Vec<u8>, Plan), String> {
    made(bytes, target, n, |stock| plan(stock, target, n))
}

/// The stash file with one `from` turned into one of the next lower rune.
fn downgraded(bytes: &[u8], from: Stone) -> Result<(Vec<u8>, Plan), String> {
    let to = from.downgrade().ok_or_else(|| format!("{} can't be downgraded", from.name()))?;
    made(bytes, to, 1, |stock| Plan { uses: vec![(from, 1)], short: !stock.contains_key(&from), steps: 0 })
}

/// The stash file with `n` of `target` added and what the plan uses taken out. Everything else
/// stays as it was.
fn made(bytes: &[u8], target: Stone, n: u32, plan: impl FnOnce(&Stock) -> Plan) -> Result<(Vec<u8>, Plan), String> {
    let before = parse(bytes)?;
    let ti = stack_tab(&before)?;
    let mut goal = count(&before.0[ti].items);
    let p = plan(&goal);
    if n == 0 || p.short {
        return Err(format!("not enough runes or gems for {n}x {}", target.name()));
    }
    for (s, k) in &p.uses {
        *goal.get_mut(s).ok_or("plan uses a stone that isn't there")? -= k;
    }
    let total = goal.entry(target).or_default();
    *total += n;
    if *total > MAX_STACK {
        return Err(format!("that would be more than {MAX_STACK} {} in one stack", target.name()));
    }
    goal.retain(|_, n| *n > 0);

    let changed = |s: Stone| s == target || p.uses.iter().any(|(u, _)| *u == s);
    let mut after = before.clone();
    let items = &mut after.0[ti].items.0;
    // An ordinary stack to copy when the target has none yet.
    let template = items.iter().find(|i| stone_of(i).is_some_and(changed)).cloned().ok_or("no stack to copy")?;
    let mut done: Vec<Stone> = Vec::new();
    items.retain_mut(|it| {
        let Some(s) = stone_of(it).filter(|s| changed(*s)) else { return true };
        let left = goal.get(&s).copied().unwrap_or(0);
        if left == 0 || done.contains(&s) {
            return false;
        }
        done.push(s);
        it.advanced_stash_stack_size = Some(left as u8);
        true
    });
    if !done.contains(&target) {
        let k = goal[&target];
        let mut it = template;
        it.code = ItemCode::new(&target.code());
        it.advanced_stash_stack_size = Some(k as u8);
        it.flags.remove(ItemFlags::NEW_ITEM);
        // the game keeps the count in the grid position of these stacks too
        it.position.inv_x = (k & 15) as u8;
        it.position.inv_y = (k >> 4) as u8;
        items.push(it);
    }

    // Read the result back: exactly the planned stacks changed, nothing else did.
    let out = after.to_bytes().map_err(|e| format!("can't write the shared stash: {e}"))?;
    let check = parse(&out)?;
    let rest = |s: &D2StashSave| -> Vec<Item> {
        s.0[ti].items.iter().filter(|i| !stone_of(i).is_some_and(changed)).cloned().collect()
    };
    let same_tabs = check.0.len() == before.0.len()
        && check.0.iter().zip(&before.0).enumerate().all(|(i, (a, b))| i == ti || a == b);
    if !same_tabs || rest(&check) != rest(&before) || count(&check.0[ti].items) != goal {
        return Err("the result didn't check out, nothing was changed".into());
    }
    Ok((out, p))
}

/// Makes `n` of `target` in the stash file. `seen` is the file as the user saw it.
pub fn apply(file: &Path, seen: &[u8], target: Stone, n: u32, backups: &Path) -> Result<Plan, String> {
    write_edit(file, seen, backups, |bytes| upgraded(bytes, target, n))
}

/// Turns one `from` in the stash file into one of the next lower rune. `seen` as in `apply`.
pub fn apply_downgrade(file: &Path, seen: &[u8], from: Stone, backups: &Path) -> Result<Plan, String> {
    write_edit(file, seen, backups, |bytes| downgraded(bytes, from))
}

/// Replaces the stash file with its edited version: only with D2R closed, only if the file is
/// still what the user saw, and after a backup.
fn write_edit(
    file: &Path,
    seen: &[u8],
    backups: &Path,
    edit: impl FnOnce(&[u8]) -> Result<(Vec<u8>, Plan), String>,
) -> Result<Plan, String> {
    if d2r_running()? {
        return Err("D2R is running. Close the game first, or it overwrites the change.".into());
    }
    let bytes = std::fs::read(file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
    if bytes != seen {
        return Err("the shared stash just changed. Check the numbers and try again.".into());
    }
    let (out, p) = edit(&bytes)?;
    backup(file, &bytes, backups).map_err(|e| format!("backup failed, nothing was changed: {e}"))?;
    // Write next to it, then swap in one step, so a crash can't leave half a file.
    let tmp = file.with_extension("d2i.sptuned-tmp");
    let write = || -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&out)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, file)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("can't write {}: {e}", file.display())
    })?;
    Ok(p)
}

fn backup(file: &Path, bytes: &[u8], dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("stash");
    let to = dir.join(format!("{stem}-{ts}.d2i"));
    std::fs::write(&to, bytes)?;
    if std::fs::read(&to)? != bytes {
        return Err(std::io::Error::other("the copy doesn't match"));
    }
    let prefix = format!("{stem}-");
    let mut old: Vec<PathBuf> = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".d2i")))
        .collect();
    old.sort();
    while old.len() > BACKUPS_KEPT {
        let _ = std::fs::remove_file(old.remove(0));
    }
    Ok(())
}

/// Is the game itself (not the launcher) running?
pub fn d2r_running() -> Result<bool, String> {
    if cfg!(windows) {
        let args = ["tasklist", "/FI", "IMAGENAME eq D2R.exe", "/NH"].map(String::from);
        let o = runner::command(&args).output().map_err(|e| format!("can't check if D2R is running: {e}"))?;
        return Ok(String::from_utf8_lossy(&o.stdout).to_lowercase().contains("d2r.exe"));
    }
    let rd = std::fs::read_dir("/proc").map_err(|e| format!("can't check if D2R is running: {e}"))?;
    Ok(rd.flatten().any(|e| {
        std::fs::read(e.path().join("cmdline")).is_ok_and(|c| {
            // the bare name only counts as the program itself, not as something searched for
            c.split(|b| *b == 0).enumerate().any(|(i, a)| {
                let a = String::from_utf8_lossy(a).to_lowercase();
                (i == 0 && a == "d2r.exe") || a.ends_with("/d2r.exe") || a.ends_with("\\d2r.exe")
            })
        })
    }))
}

/// The shared stash the mod uses: newest one with a stacked page. `savepath` as in settings.toml.
pub fn find_stash(savepath: &str, hardcore: bool) -> Option<PathBuf> {
    let name = if hardcore { "ModernSharedStashHardCoreV2.d2i" } else { "ModernSharedStashSoftCoreV2.d2i" };
    runner::save_dirs()
        .into_iter()
        // the game resolves savepath from "<saves>/mods/"
        .map(|d| if savepath == "../" { d } else { d.join("mods").join(savepath.trim_matches('/')) })
        .map(|d| d.join(name))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max()
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use d2s::{D2StashTab, ItemPosition, ItemMode, StorePage};

    fn s(code: &str) -> Stone {
        Stone::from_code(code).unwrap()
    }
    fn stock(v: &[(&str, u32)]) -> Stock {
        v.iter().map(|(c, n)| (s(c), *n)).collect()
    }

    fn stack(code: &str, n: u8) -> Item {
        Item {
            flags: ItemFlags::from_bits_retain(0x00a0_0010),
            version: 5,
            position: ItemPosition { mode: ItemMode::Stored, store_page: StorePage::Stash, inv_x: n & 15, inv_y: n >> 4, ..Default::default() },
            level: 1,
            quality: d2s::ItemQuality::Normal,
            advanced_stash_stack_size: Some(n),
            ..Item::new(code)
        }
    }

    fn stash(v: &[(&str, u8)]) -> Vec<u8> {
        let tab = |t| D2StashTab { stash_format: 2, save_version: 105, gold: 77, tab_type: t, ..Default::default() };
        let mut adv = tab(StashTabType::AdvancedStash);
        adv.items.0 = v.iter().map(|(c, n)| stack(c, *n)).collect();
        let bytes = D2StashSave(vec![tab(StashTabType::Normal), adv]).to_bytes().unwrap();
        // normalise once, so the test file is what a read gives back
        D2StashSave::from_bytes(&bytes).unwrap().to_bytes().unwrap()
    }

    #[test]
    fn recipes_match_the_cube() {
        let r = |c: &str| s(c).recipe().map(|(l, n, g)| (l.code(), n, g.map(Stone::code)));
        assert_eq!(r("r01"), None);
        assert_eq!(r("r02"), Some(("r01".into(), 3, None)));
        assert_eq!(r("r10"), Some(("r09".into(), 3, None)));
        assert_eq!(r("r11"), Some(("r10".into(), 3, Some("gcy".into()))));
        assert_eq!(r("r21"), Some(("r20".into(), 3, Some("gfg".into()))));
        assert_eq!(r("r22"), Some(("r21".into(), 2, Some("gfw".into()))));
        assert_eq!(r("r30"), Some(("r29".into(), 2, Some("gzv".into()))));
        assert_eq!(r("r33"), Some(("r32".into(), 2, Some("glg".into()))));
        assert_eq!(r("gpv"), Some(("gzv".into(), 3, None)));
    }

    #[test]
    fn icon_names_match_the_game() {
        assert_eq!(s("r01").icon_path(), "rune/el_rune.sprite");
        assert_eq!(s("glb").icon_path(), "gem/flawless_saphire.sprite");
        assert_eq!(s("sku").icon_path(), "gem/skull.sprite");
        assert!(decode_sprite(b"SpA1").is_none());
    }

    #[test]
    fn plans_use_higher_stacks_first() {
        let p = plan(&stock(&[("r01", 30), ("r02", 2)]), s("r03"), 1);
        assert_eq!(p, Plan { uses: vec![(s("r02"), 2), (s("r01"), 3)], short: false, steps: 2 });
    }

    #[test]
    fn plans_combine_gems() {
        // Amn needs 3 Thul + chipped topaz; Ko needs a flawed amethyst, made from 3 chipped
        let p = plan(&stock(&[("r17", 3), ("gcv", 4)]), s("r18"), 1);
        assert_eq!(p, Plan { uses: vec![(s("r17"), 3), (s("gcv"), 3)], short: false, steps: 2 });
        // the same gem asked for by two steps
        let st = stock(&[("r16", 9), ("gfy", 1), ("gcy", 5), ("gfv", 1)]);
        assert!(plan(&st, s("r18"), 1).short); // one chipped topaz too few
        let st = stock(&[("r16", 9), ("gfy", 1), ("gcy", 6), ("gfv", 1)]);
        assert!(!plan(&st, s("r18"), 1).short);
    }

    #[test]
    fn own_stack_is_not_used_and_limits_hold() {
        assert_eq!(max_makeable(&stock(&[("r05", 7)]), s("r05")), 0);
        assert!(plan(&stock(&[("r08", 2)]), s("r09"), 1).short);
        assert_eq!(max_makeable(&stock(&[("r01", 28)]), s("r03")), 3);
        assert_eq!(max_makeable(&stock(&[("r01", 28), ("r02", 98)]), s("r02")), 1);
    }

    #[test]
    fn file_edit_changes_only_the_stacks() {
        let f = stash(&[("r02", 5), ("pk1", 4), ("r01", 7), ("gcr", 2)]);
        let (out, _) = upgraded(&f, s("r03"), 2).unwrap(); // 6 Eld: 5 there + 1 from 3 El
        let want = stock(&[("r01", 4), ("r03", 2), ("gcr", 2)]);
        assert_eq!(read_stock(&out).unwrap(), want);
        let keys: Vec<_> = parse(&out).unwrap().0[1].items.iter().filter(|i| i.code_string() == "pk1").cloned().collect();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].advanced_stash_stack_size, Some(4));
        assert_eq!(read_counts(&out).unwrap()["pk1"], 4);
        // adding to a stack that is already there
        assert!(upgraded(&f, s("r02"), 0).is_err());
        let (out, _) = upgraded(&f, s("r02"), 1).unwrap();
        assert_eq!(read_stock(&out).unwrap()[&s("r02")], 6);
    }

    #[test]
    fn refuses_what_it_should() {
        let f = stash(&[("r01", 2)]);
        assert!(upgraded(&f, s("r02"), 1).is_err());
        let full = stash(&[("r01", 9), ("r02", 99)]);
        assert!(upgraded(&full, s("r02"), 1).is_err());
        assert!(read_stock(b"not a stash file, but long enough to hold a tab header............").is_err());
        let mut tail = f.clone();
        tail.extend_from_slice(b"extra");
        assert!(read_stock(&tail).is_err());
    }

    #[test]
    fn downgrade_moves_one_rune_down() {
        // the last Zod becomes a new Cham stack, gems and keys stay
        let f = stash(&[("r33", 1), ("pk1", 4), ("glg", 2)]);
        let (out, p) = downgraded(&f, s("r33")).unwrap();
        assert_eq!(p.uses, vec![(s("r33"), 1)]);
        assert_eq!(read_stock(&out).unwrap(), stock(&[("r32", 1), ("glg", 2)]));
        assert_eq!(read_counts(&out).unwrap()["pk1"], 4);
        let cham = parse(&out).unwrap().0[1].items.iter().find(|i| i.code_string() == "r32").cloned().unwrap();
        assert_eq!((cham.position.inv_x, cham.position.inv_y), (1, 0));
        // adding to a stack that is already there
        let f = stash(&[("r32", 5), ("r33", 3)]);
        let (out, _) = downgraded(&f, s("r33")).unwrap();
        assert_eq!(read_stock(&out).unwrap(), stock(&[("r32", 6), ("r33", 2)]));
    }

    #[test]
    fn downgrade_refuses_what_it_should() {
        let f = stash(&[("r01", 5), ("r32", 99), ("r33", 1), ("gpv", 3)]);
        assert!(downgraded(&f, s("r20")).is_err()); // none there
        assert!(downgraded(&f, s("r01")).is_err()); // nothing below El
        assert!(downgraded(&f, s("r33")).is_err()); // the Cham stack is full
        assert!(downgraded(&f, s("gpv")).is_err()); // gems
        assert_eq!(s("r02").downgrade(), Some(s("r01")));
        assert_eq!(s("r01").downgrade(), None);
        assert_eq!(s("gpv").downgrade(), None);
    }

    /// Every craft and downgrade possible on a real stash: `SPTUNED_TEST_STASH=<copy of a .d2i> cargo test real_stash`.
    #[test]
    fn real_stash() {
        let Ok(f) = std::env::var("SPTUNED_TEST_STASH") else { return };
        let bytes = std::fs::read(f).unwrap();
        let st = read_stock(&bytes).unwrap();
        let (r, g) = Stone::targets();
        for t in r.into_iter().chain(g) {
            let max = max_makeable(&st, t);
            for n in 1..=max {
                upgraded(&bytes, t, n).unwrap();
            }
            println!("{:<18} have {:>2}  can make {max}", t.name(), st.get(&t).copied().unwrap_or(0));
        }
        for (from, have) in &st {
            let Some(to) = from.downgrade() else { continue };
            let to_have = st.get(&to).copied().unwrap_or(0);
            let res = downgraded(&bytes, *from);
            if to_have >= MAX_STACK {
                assert!(res.is_err());
                continue;
            }
            let after = read_stock(&res.unwrap().0).unwrap();
            assert_eq!(after.get(from).copied().unwrap_or(0), have - 1);
            assert_eq!(after[&to], to_have + 1);
            println!("{:<18} have {have:>2}  downgrades to {}", from.name(), to.name());
        }
    }

    #[test]
    fn apply_backs_up_and_checks_for_changes() {
        let dir = std::env::temp_dir().join(format!("sptuned-upgrade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("ModernSharedStashSoftCoreV2.d2i");
        let old = stash(&[("r01", 9)]);
        std::fs::write(&file, &old).unwrap();
        if !d2r_running().unwrap() {
            assert!(apply(&file, b"older", s("r02"), 1, &dir.join("b")).is_err());
            assert_eq!(std::fs::read(&file).unwrap(), old);
            apply(&file, &old, s("r02"), 2, &dir.join("b")).unwrap();
            assert_eq!(read_stock(&std::fs::read(&file).unwrap()).unwrap(), stock(&[("r01", 3), ("r02", 2)]));
            let b: Vec<_> = std::fs::read_dir(dir.join("b")).unwrap().flatten().collect();
            assert_eq!(b.len(), 1);
            assert_eq!(std::fs::read(b[0].path()).unwrap(), old);
            // a downgrade goes the same guarded way
            let now = std::fs::read(&file).unwrap();
            assert!(apply_downgrade(&file, &old, s("r02"), &dir.join("d")).is_err());
            assert_eq!(std::fs::read(&file).unwrap(), now);
            apply_downgrade(&file, &now, s("r02"), &dir.join("d")).unwrap();
            assert_eq!(read_stock(&std::fs::read(&file).unwrap()).unwrap(), stock(&[("r01", 4), ("r02", 1)]));
            let b: Vec<_> = std::fs::read_dir(dir.join("d")).unwrap().flatten().collect();
            assert_eq!(b.len(), 1);
            assert_eq!(std::fs::read(b[0].path()).unwrap(), now);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
