//! Stash and cube parts (bigger stash tabs, bigger Horadric Cube), port of tools/stash.py.
//! Ports of olegbl's Expanded Stash / Expanded Cube: inventory.txt grids, the stash and
//! cube UI layouts (keyboard + controller) and background sprites from assets/olegbl/.

use super::ljson::{self, V};
use super::table::*;
use std::path::Path;

pub const TAB_MODES: [&str; 2] = ["keep", "merge"];
const TABS: [&str; 3] = ["Gems", "Consumables", "Runes"];
const STASH_ROWS: [&str; 4] = ["Bank Page 1", "Bank Page2", "Big Bank Page 1", "Big Bank Page2"];
const CUBE_ROWS: [&str; 2] = ["Transmogrify Box Page 1", "Transmogrify Box2"];
pub const STASH_GRID: (i64, i64) = (16, 13);
pub const CUBE_GRID_X: i64 = 6;

type Rect = (i64, i64, i64, i64);
struct Patch {
    name: &'static str,
    full: Rect,
    low: Rect,
}
const CUBE_BOX: Patch = Patch { name: "cube_box", full: (408, 762, 637, 440), low: (202, 379, 322, 224) };
const STASH_CUBE: Patch = Patch { name: "stash_cube", full: (525, 426, 639, 442), low: (261, 211, 323, 225) };
const STASH_CUBE_CTRL: Patch =
    Patch { name: "stash_cube_controller", full: (558, 545, 639, 442), low: (278, 270, 323, 225) };
const CUBE_BOX_CONTROLLER: (i64, i64) = (68, -182);

struct Geo {
    fill: Rect,
    blank: Rect,
    crop: Rect,
    dest: (i64, i64),
}
const KBD: Geo = Geo { fill: (58, 177, 1569, 1273), blank: (880, 500, 720, 400), crop: (65, 212, 1032, 1228), dest: (327, 212) };
const CTRL: Geo = Geo { fill: (91, 295, 1569, 1274), blank: (930, 645, 360, 340), crop: (116, 14, 1072, 1273), dest: (339, 295) };
const KBD_SHIFT: (i64, i64) = (262, 0);
const CTRL_SHIFT: (i64, i64) = (-143, 5);

const P_STASH: &str = "global/ui/panel/stash/";
const P_CTRL: &str = "global/ui/controller/panel/stash/v2/";
const P_CUBE: &str = "global/ui/panel/horadric_cube/";
const P_CTRL_CUBE: &str = "global/ui/controller/panel/horadriccube/v2/";
const P_ADD: &str = "global/ui/panel/stash/additionalstash/";
const P_CTRL_ADD: &str = "global/ui/controller/panel/stash/v2/additionalstash/";

// ------------------------------------------------------------------ sprites
#[derive(Clone)]
pub struct Sprite {
    head: Vec<u8>,
    w: i64,
    h: i64,
    px: Vec<u8>,
}

impl Sprite {
    pub fn parse(data: &[u8]) -> Res<Sprite> {
        if data.len() < 40 || &data[..4] != b"SpA1" {
            return Err("not a SpA1 sprite".into());
        }
        let w = u32::from_le_bytes(data[8..12].try_into().unwrap()) as i64;
        let h = u32::from_le_bytes(data[12..16].try_into().unwrap()) as i64;
        let n = (w * h * 4) as usize;
        if data.len() < 40 + n {
            return Err("sprite is truncated".into());
        }
        Ok(Sprite { head: data[..40].to_vec(), w, h, px: data[40..40 + n].to_vec() })
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.head.clone();
        out.extend_from_slice(&self.px);
        out
    }
    fn blit(&mut self, src: &Sprite, mut sx: i64, mut sy: i64, mut w: i64, mut h: i64, mut dx: i64, mut dy: i64) {
        if dx < 0 {
            sx -= dx;
            w += dx;
            dx = 0;
        }
        if dy < 0 {
            sy -= dy;
            h += dy;
            dy = 0;
        }
        if sx < 0 {
            dx -= sx;
            w += sx;
            sx = 0;
        }
        if sy < 0 {
            dy -= sy;
            h += sy;
            sy = 0;
        }
        w = w.min(self.w - dx).min(src.w - sx);
        h = h.min(self.h - dy).min(src.h - sy);
        if w <= 0 || h <= 0 {
            return;
        }
        for r in 0..h {
            let s = (((sy + r) * src.w + sx) * 4) as usize;
            let d = (((dy + r) * self.w + dx) * 4) as usize;
            let n = (w * 4) as usize;
            self.px[d..d + n].copy_from_slice(&src.px[s..s + n]);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn fill_mirrored(&mut self, src: &Sprite, sx: i64, sy: i64, sw: i64, sh: i64, x: i64, y: i64, w: i64, h: i64) {
        let w = w.min(self.w - x);
        let h = h.min(self.h - y);
        if w <= 0 || h <= 0 {
            return;
        }
        let mut rows: Vec<Option<Vec<u8>>> = vec![None; sh as usize];
        for r in 0..h {
            let m = r % (2 * sh);
            let pr = if m < sh { m } else { 2 * sh - 1 - m };
            if rows[pr as usize].is_none() {
                let o = (((sy + pr) * src.w + sx) * 4) as usize;
                let fwd = &src.px[o..o + (sw * 4) as usize];
                let mut cyc = fwd.to_vec();
                for i in (0..sw as usize).rev() {
                    cyc.extend_from_slice(&fwd[i * 4..i * 4 + 4]);
                }
                let mut row = Vec::with_capacity((w * 4) as usize);
                while (row.len() as i64) < w * 4 {
                    row.extend_from_slice(&cyc);
                }
                row.truncate((w * 4) as usize);
                rows[pr as usize] = Some(row);
            }
            let d = (((y + r) * self.w + x) * 4) as usize;
            self.px[d..d + (w * 4) as usize].copy_from_slice(rows[pr as usize].as_ref().unwrap());
        }
    }
}

fn sc2(t: (i64, i64), low: bool) -> (i64, i64) {
    if low { (t.0.div_euclid(2), t.1.div_euclid(2)) } else { t }
}
fn sc4(t: Rect, low: bool) -> Rect {
    if low { (t.0.div_euclid(2), t.1.div_euclid(2), t.2.div_euclid(2), t.3.div_euclid(2)) } else { t }
}

struct Src<'a> {
    assets: &'a Path,
    hd: &'a Path,
}

impl Src<'_> {
    fn asset(&self, rel: &str) -> Res<Vec<u8>> {
        let p = self.assets.join(format!("{rel}.z"));
        let z = std::fs::read(&p).map_err(|_| format!("stash: missing {} (part of the repo; git pull)", p.display()))?;
        miniz_oxide::inflate::decompress_to_vec_zlib(&z).map_err(|e| format!("stash: {} is damaged: {e:?}", p.display()))
    }
    fn asset_sprite(&self, rel: &str) -> Res<Sprite> {
        Sprite::parse(&self.asset(rel)?)
    }
    fn vanilla(&self, rel: &str) -> Res<Sprite> {
        Sprite::parse(&vanilla(self.hd, rel)?)
    }
    fn with_cube_box(&self, tab: &Sprite, low: bool, offset: (i64, i64)) -> Res<Sprite> {
        let lo = if low { ".lowend" } else { "" };
        let bx = self.asset_sprite(&format!("patches/cube_box{lo}.sprite"))?;
        let r = if low { CUBE_BOX.low } else { CUBE_BOX.full };
        let (ox, oy) = sc2(offset, low);
        let mut out = tab.clone();
        out.blit(&bx, 0, 0, bx.w, bx.h, r.0 + ox, r.1 + oy);
        Ok(out)
    }
}

fn vanilla(root: &Path, rel: &str) -> Res<Vec<u8>> {
    let p = rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s));
    std::fs::read(&p).map_err(|_| {
        format!(
            "stash/cube: missing {}. Extract it from the game: tools/casc_extract.py --filter \"ui/layouts/\" --filter \"additionalstash/\" (see README)",
            p.display()
        )
    })
}

fn tab_composite(base: &Sprite, blank: &Sprite, tab: &Sprite, g: &Geo, low: bool) -> Sprite {
    let mut out = base.clone();
    let (bx, by, bw, bh) = sc4(g.blank, low);
    let (fx, fy, fw, fh) = sc4(g.fill, low);
    out.fill_mirrored(blank, bx, by, bw, bh, fx, fy, fw, fh);
    let (cx, cy, cw, ch) = sc4(g.crop, low);
    let (dx, dy) = sc2(g.dest, low);
    out.blit(tab, cx, cy, cw, ch, dx, dy);
    out
}

/// (path under data/hd/, sprite bytes) for the enabled parts.
pub fn sprites(assets: &Path, data_root: &Path, stash_on: bool, tabs: &str, cube_on: bool) -> Res<Vec<(String, Vec<u8>)>> {
    let hd = data_root.join("hd");
    let s = Src { assets, hd: &hd };
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for lo in ["", ".lowend"] {
        let low = !lo.is_empty();
        if stash_on {
            for p in [
                format!("{P_STASH}BasicStash_Expanded"),
                format!("{P_CTRL}BasicStash_Expanded_Controller"),
                format!("{P_CTRL}classic_stashpanelbg_expanded"),
            ] {
                out.push((format!("{p}{lo}.sprite"), s.asset(&format!("ExpandedStash/{p}{lo}.sprite"))?));
            }
            if tabs == "merge" {
                for (p, patch, cube_name) in [
                    (format!("{P_STASH}AdvancedStash_Expanded"), &STASH_CUBE, format!("{P_STASH}AdvancedStash_Expanded_Cube")),
                    (
                        format!("{P_CTRL}AdvancedStash_Expanded_Controller"),
                        &STASH_CUBE_CTRL,
                        format!("{P_CTRL}AdvancedStash_Expanded_Cube_Controller"),
                    ),
                ] {
                    let img = s.asset(&format!("ExpandedStash/{p}{lo}.sprite"))?;
                    if cube_on {
                        let mut sp = Sprite::parse(&img)?;
                        let bx = s.asset_sprite(&format!("patches/{}{lo}.sprite", patch.name))?;
                        let r = if low { patch.low } else { patch.full };
                        sp.blit(&bx, 0, 0, bx.w, bx.h, r.0, r.1);
                        out.push((format!("{cube_name}{lo}.sprite"), sp.to_bytes()));
                    } else {
                        out.push((format!("{p}{lo}.sprite"), img));
                    }
                }
            } else {
                let kb = s.asset_sprite(&format!("ExpandedStash/{P_STASH}BasicStash_Expanded{lo}.sprite"))?;
                let kblank = s.asset_sprite(&format!("ExpandedStash/{P_STASH}AdvancedStash_Expanded{lo}.sprite"))?;
                let cb = s.asset_sprite(&format!("ExpandedStash/{P_CTRL}BasicStash_Expanded_Controller{lo}.sprite"))?;
                let cblank = s.asset_sprite(&format!("ExpandedStash/{P_CTRL}AdvancedStash_Expanded_Controller{lo}.sprite"))?;
                for t in TABS {
                    let tl = t.to_lowercase();
                    let mut tab = s.vanilla(&format!("{P_ADD}panel_additionalstash_{tl}{lo}.sprite"))?;
                    if cube_on {
                        tab = s.with_cube_box(&tab, low, (0, 0))?;
                    }
                    out.push((format!("{P_STASH}SPTuned_Stash_{t}{lo}.sprite"), tab_composite(&kb, &kblank, &tab, &KBD, low).to_bytes()));
                    let mut ctab = s.vanilla(&format!("{P_CTRL_ADD}advancedstash_{tl}_console{lo}.sprite"))?;
                    if cube_on {
                        ctab = s.with_cube_box(&ctab, low, CUBE_BOX_CONTROLLER)?;
                    }
                    out.push((
                        format!("{P_CTRL}SPTuned_Stash_{t}_Controller{lo}.sprite"),
                        tab_composite(&cb, &cblank, &ctab, &CTRL, low).to_bytes(),
                    ));
                }
            }
        }
        if cube_on {
            for p in [
                format!("{P_CUBE}horadriccube_bg_expanded"),
                format!("{P_CTRL_CUBE}horadriccubebg_expanded"),
                format!("{P_ADD}HoradricCubeCover"),
            ] {
                out.push((format!("{p}{lo}.sprite"), s.asset(&format!("ExpandedCube/{p}{lo}.sprite"))?));
            }
            if !stash_on {
                for t in TABS {
                    let tl = t.to_lowercase();
                    let k = format!("{P_ADD}panel_additionalstash_{tl}{lo}.sprite");
                    let v = s.with_cube_box(&s.vanilla(&k)?, low, (0, 0))?.to_bytes();
                    out.push((k, v));
                    let k = format!("{P_CTRL_ADD}advancedstash_{tl}_console{lo}.sprite");
                    let v = s.with_cube_box(&s.vanilla(&k)?, low, CUBE_BOX_CONTROLLER)?.to_bytes();
                    out.push((k, v));
                }
            }
        }
    }
    Ok(out)
}

/// Every sprite path these parts can write (stale ones are removed).
pub fn managed_sprites() -> Vec<String> {
    let mut names: Vec<String> = [
        format!("{P_STASH}BasicStash_Expanded"),
        format!("{P_CTRL}BasicStash_Expanded_Controller"),
        format!("{P_CTRL}classic_stashpanelbg_expanded"),
        format!("{P_STASH}AdvancedStash_Expanded"),
        format!("{P_CTRL}AdvancedStash_Expanded_Controller"),
        format!("{P_STASH}AdvancedStash_Expanded_Cube"),
        format!("{P_CTRL}AdvancedStash_Expanded_Cube_Controller"),
        format!("{P_CUBE}horadriccube_bg_expanded"),
        format!("{P_CTRL_CUBE}horadriccubebg_expanded"),
        format!("{P_ADD}HoradricCubeCover"),
    ]
    .into();
    for t in TABS {
        let tl = t.to_lowercase();
        names.push(format!("{P_STASH}SPTuned_Stash_{t}"));
        names.push(format!("{P_CTRL}SPTuned_Stash_{t}_Controller"));
        names.push(format!("{P_ADD}panel_additionalstash_{tl}"));
        names.push(format!("{P_CTRL_ADD}advancedstash_{tl}_console"));
    }
    names.iter().flat_map(|n| [format!("{n}.sprite"), format!("{n}.lowend.sprite")]).collect()
}

// ------------------------------------------------------------------ tables
pub fn apply_inventory(rows: &mut Table, stash_on: bool, cube_on: bool) -> Res<Vec<String>> {
    let h = header(rows);
    let (gx, gy) = (col(&h, "gridX")?, col(&h, "gridY")?);
    let mut log = Vec::new();
    for r in rows.iter_mut().skip(1) {
        if stash_on && STASH_ROWS.contains(&r[0].as_str()) {
            r[gx] = STASH_GRID.0.to_string();
            r[gy] = STASH_GRID.1.to_string();
            log.push(r[0].clone());
        }
        if cube_on && CUBE_ROWS.contains(&r[0].as_str()) {
            r[gx] = CUBE_GRID_X.to_string();
            log.push(r[0].clone());
        }
    }
    Ok(log)
}

// ------------------------------------------------------------------ layouts
fn process_nodes(node: &mut V, h: &mut dyn FnMut(&str, &mut V) -> bool) -> bool {
    if !node.is_obj() {
        return true;
    }
    let name = node.get("name").and_then(V::as_str).unwrap_or("\u{0}none").to_string();
    if !h(&name, node) {
        return false;
    }
    if let Some(V::Arr(a)) = node.get_mut("children") {
        let old = std::mem::take(a);
        *a = old.into_iter().filter_map(|mut c| if process_nodes(&mut c, h) { Some(c) } else { None }).collect();
    }
    true
}

fn find_node<'a>(node: &'a mut V, name: &str) -> Option<&'a mut V> {
    if !node.is_obj() {
        return None;
    }
    if node.get("name").and_then(V::as_str) == Some(name) {
        return Some(node);
    }
    if let Some(V::Arr(a)) = node.get_mut("children") {
        for c in a.iter_mut() {
            if let Some(r) = find_node(c, name) {
                return Some(r);
            }
        }
    }
    None
}

fn fields(node: &mut V) -> Option<&mut V> {
    node.get_mut("fields").filter(|f| f.is_obj())
}
/// fields.rect if it is an object.
fn rect(node: &mut V) -> Option<&mut V> {
    fields(node)?.get_mut("rect").filter(|r| r.is_obj())
}
fn ensure_rect(node: &mut V) -> &mut V {
    let f = node.get_mut("fields").expect("fields");
    if !f.get("rect").is_some_and(V::is_obj) {
        f.set("rect", V::Obj(vec![]));
    }
    f.get_mut("rect").unwrap()
}
fn mv(r: &mut V, dx: i64, dy: i64) {
    if let Some(x) = r.get("x").and_then(V::as_int) {
        r.set("x", V::Int(x + dx));
    }
    if let Some(y) = r.get("y").and_then(V::as_int) {
        r.set("y", V::Int(y + dy));
    }
}
fn set_xy(r: &mut V, x: i64, y: i64) {
    r.set("x", V::Int(x));
    r.set("y", V::Int(y));
}
fn shift_children(node: &mut V, d: (i64, i64)) {
    if let Some(V::Arr(a)) = node.get_mut("children") {
        for c in a.iter_mut() {
            if c.is_obj() {
                if let Some(r) = rect(c) {
                    mv(r, d.0, d.1);
                }
            }
        }
    }
}
fn sub<'a>(v: &'a mut V, k: &str) -> Option<&'a mut V> {
    v.get_mut(k)
}

const GEMS: [&str; 35] = [
    "gcw", "gfw", "gsw", "glw", "gpw", "gcg", "gfg", "gsg", "glg", "gpg", "gcr", "gfr", "gsr", "glr", "gpr", "gcy", "gfy", "gsy",
    "gly", "gpy", "gcv", "gfv", "gsv", "gzv", "gpv", "gcb", "gfb", "gsb", "glb", "gpb", "skc", "skf", "sku", "skl", "skz",
];

fn slot(code: &str, w: i64, h: i64, x: i64, y: i64) -> V {
    V::obj(&[
        ("type", V::Str("AdvancedStashSlotWidget".into())),
        ("name", V::Str(code.into())),
        (
            "fields",
            V::obj(&[
                ("rect", V::obj(&[("width", V::Int(w)), ("height", V::Int(h)), ("x", V::Int(x)), ("y", V::Int(y))])),
                ("itemCode", V::Str(code.into())),
            ]),
        ),
    ])
}

fn merged_slots(ox: i64, oy: i64) -> Vec<V> {
    let mut out = Vec::new();
    let (x, y) = (100 + ox, 911 + oy);
    for (i, c) in GEMS.iter().enumerate() {
        let i = i as i64;
        out.push(slot(c, 98, 98, x + (i / 5) * 100, y + (i % 5) * 100));
    }
    let x = 890 + ox;
    for i in 0..33i64 {
        out.push(slot(&format!("r{:02}", i + 1), 98, 98, x + ((i % 7) + if i >= 28 { 1 } else { 0 }) * 100, y + (i / 7) * 100));
    }
    let y = 197 + oy;
    for (i, c) in ["ua1", "ua2", "ua3", "ua4", "ua5"].iter().enumerate() {
        out.push(slot(c, 98, 196, 100 + ox + i as i64 * 100, y));
    }
    for (i, c) in ["pk1", "pk2", "pk3"].iter().enumerate() {
        out.push(slot(c, 98, 196, 630 + ox + i as i64 * 100, y));
    }
    for (i, c) in ["rvs", "rvl"].iter().enumerate() {
        out.push(slot(c, 98, 98, 960 + ox, y + i as i64 * 100));
    }
    for (i, c) in ["xa1", "xa2", "xa3", "xa4", "xa5"].iter().enumerate() {
        out.push(slot(c, 98, 98, 1090 + ox + i as i64 * 100, y));
    }
    for (i, c) in ["toa", "tes", "ceh", "bet", "fed"].iter().enumerate() {
        out.push(slot(c, 98, 98, 1090 + ox + i as i64 * 100, y + 100));
    }
    for (i, c) in ["dhn", "bey", "mbr"].iter().enumerate() {
        out.push(slot(c, 98, 98, 1290 + ox + i as i64 * 100, y + 200));
    }
    out
}

fn drop_tabs(f: &mut V) {
    let ts: Vec<String> = match f.get("textStrings") {
        Some(V::Arr(a)) => a.iter().map(|v| v.as_str().unwrap_or("\u{0}").to_string()).collect(),
        _ => return,
    };
    let idx: Vec<usize> = ["@gems", "@runes"].iter().filter_map(|k| ts.iter().position(|t| t == k)).collect();
    if let Some(n) = f.get("tabCount").and_then(V::as_int) {
        f.set("tabCount", V::Int(n - idx.len() as i64));
    }
    for k in ["inactiveFrames", "activeFrames", "disabledFrames", "textStrings"] {
        if let Some(V::Arr(a)) = f.get_mut(k) {
            let old = std::mem::take(a);
            *a = old.into_iter().enumerate().filter(|(i, _)| !idx.contains(i)).map(|(_, v)| v).collect();
        }
    }
}

fn map_bg(f: &mut V, m: &[(String, String)]) {
    if let Some(V::Arr(a)) = f.get_mut("backgroundFile") {
        for v in a.iter_mut() {
            if let V::Str(s) = v {
                if let Some((_, to)) = m.iter().find(|(from, _)| from == s) {
                    *s = to.clone();
                }
            }
        }
    }
}

fn profile_hd(d: &mut V) {
    d.set("LeftPanelRect_ExpandedStash", V::obj(&[("x", V::Int(236)), ("y", V::Int(-651)), ("width", V::Int(1687)), ("height", V::Int(1507))]));
    d.set("PanelClickCatcherRect_ExpandedStash", V::obj(&[("x", V::Int(0)), ("y", V::Int(0)), ("width", V::Int(1687)), ("height", V::Int(1507))]));
    d.set("LeftHingeRect", V::obj(&[("x", V::Int(-261)), ("y", V::Int(630))]));
}

fn profile_lv(d: &mut V) {
    d.set(
        "LeftPanelRect_ExpandedStash",
        V::obj(&[("x", V::Int(0)), ("y", V::Int(-856)), ("width", V::Int(1687)), ("height", V::Int(1507)), ("scale", V::Raw("1.16".into()))]),
    );
}

fn bank_original(d: &mut V) {
    process_nodes(d, &mut |name, node| {
        if name == "BankOriginalLayout" {
            if let Some(f) = fields(node) {
                f.set("rect", V::Str("$LeftPanelRect_ExpandedStash".into()));
            }
        }
        if name == "grid" {
            if let Some(cc) = fields(node).and_then(|f| sub(f, "cellCount")) {
                set_cells(cc);
            }
            if let Some(r) = rect(node) {
                mv(r, -229, -572);
            }
        }
        if name == "click_catcher" {
            if let Some(f) = fields(node) {
                f.set("rect", V::Str("$PanelClickCatcherRect_ExpandedStash".into()));
            }
        }
        if name == "background" {
            if let Some(f) = fields(node) {
                f.set("filename", V::Str("PANEL\\Stash\\BasicStash_Expanded".into()));
                f.set("rect", V::obj(&[("x", V::Int(0)), ("y", V::Int(0))]));
            }
        }
        match name {
            "gold_amount" => {
                if let Some(r) = rect(node) {
                    set_xy(r, 136, 77);
                }
            }
            "gold_withdraw" => {
                if let Some(r) = rect(node) {
                    set_xy(r, 76, 74);
                }
            }
            "title" => {
                if let Some(f) = fields(node) {
                    if f.get("rect").is_some_and(V::truthy) {
                        f.set(
                            "rect",
                            V::obj(&[("x", V::Raw("353.5".into())), ("y", V::Int(64)), ("width", V::Int(972)), ("height", V::Int(71))]),
                        );
                    }
                }
            }
            "close" => {
                if let Some(r) = rect(node) {
                    mv(r, 525, 0);
                }
            }
            _ => {}
        }
        true
    });
}

fn set_cells(cc: &mut V) {
    cc.set("x", V::Int(STASH_GRID.0));
    cc.set("y", V::Int(STASH_GRID.1));
}

fn bank_expansion(d: &mut V, tabs: &str) {
    let merge = tabs == "merge";
    let bg = "PANEL\\Stash\\BasicStash_Expanded";
    process_nodes(d, &mut |name, node| {
        if matches!(name, "PreviousSeasonToggleDisplay" | "PreviousLadderSeasonBankTabs" | "title") {
            return false;
        }
        let has_f = node.get("fields").is_some_and(V::is_obj);
        if merge && matches!(name, "advancedstash_materials" | "advancedstash_runes") {
            node.set("children", V::Arr(vec![]));
        }
        if merge && name == "advancedstash_gems" {
            node.set("children", V::Arr(merged_slots(0, 0)));
        }
        if !merge && matches!(name, "advancedstash_gems" | "advancedstash_materials" | "advancedstash_runes" | "advancedstash_horadriccube") {
            shift_children(node, KBD_SHIFT);
        }
        if merge && has_f {
            for (n, (x, y)) in [("horadriccube_grid", (551, 450)), ("horadriccube_cover", (552, 451)), ("convert", (382, 589))] {
                if name == n {
                    set_xy(ensure_rect(node), x, y);
                }
            }
        }
        if name == "BankExpansionLayout" && has_f {
            let f = fields(node).unwrap();
            if f.get("backgroundFile").is_some_and(V::truthy) {
                let mut m = vec![
                    ("PANEL\\Stash\\StashPanel_BG_Personal".to_string(), bg.to_string()),
                    ("PANEL\\Stash\\StashPanel_BG_Shared".to_string(), bg.to_string()),
                ];
                for t in TABS {
                    m.push((
                        format!("PANEL\\Stash\\AdditionalStash\\PANEL_AdditionalStash_{t}"),
                        if merge { "PANEL\\Stash\\AdvancedStash_Expanded".to_string() } else { format!("PANEL\\Stash\\SPTuned_Stash_{t}") },
                    ));
                }
                map_bg(f, &m);
            }
        }
        if name == "grid" && has_f {
            let f = fields(node).unwrap();
            if !f.get("cellCount").is_some_and(V::is_obj) {
                f.set("cellCount", V::Obj(vec![]));
            }
            set_cells(f.get_mut("cellCount").unwrap());
            mv(ensure_rect(node), -37 + 6, -58 + 16);
        }
        if name == "background" && has_f {
            fields(node).unwrap().set("filename", V::Str(bg.into()));
        }
        if name == "BankTabs" && has_f {
            mv(ensure_rect(node), -30 - 2, -56 + 18);
            let f = fields(node).unwrap();
            f.set("tabSize", V::obj(&[("x", V::Int(197)), ("y", V::Int(75))]));
            f.set("tabPadding", V::obj(&[("x", V::Int(0)), ("y", V::Int(0))]));
            if merge {
                drop_tabs(f);
            }
        }
        match name {
            "gold_amount" => {
                if let Some(r) = rect(node) {
                    set_xy(r, 1254 + 60, 61);
                }
            }
            "gold_withdraw" => {
                if let Some(r) = rect(node) {
                    set_xy(r, 1254, 58);
                }
            }
            "StashNavigation" => {
                if let Some(r) = rect(node) {
                    set_xy(r, 129, 37);
                }
            }
            _ => {}
        }
        true
    });
}

fn controller_overlay(d: &mut V) {
    if let Some(V::Arr(a)) = d.get_mut("children") {
        for c in a.iter_mut() {
            if c.get("name").and_then(V::as_str) != Some("Anchor") {
                continue;
            }
            if let Some(V::Arr(b)) = c.get_mut("children") {
                for s in b.iter_mut() {
                    if s.get("name").and_then(V::as_str) == Some("ControllerCursorBounds") {
                        if let Some(f) = s.get_mut("fields") {
                            f.remove("fitToParent");
                            f.set("rect", V::obj(&[("x", V::Int(-285)), ("y", V::Int(0)), ("width", V::Int(2880 + 285)), ("height", V::Int(1763))]));
                        }
                    }
                }
            }
        }
    }
}

fn frect(node: &mut V) -> Option<&mut V> {
    node.get_mut("fields")?.get_mut("rect")
}

fn controller_bank_original(d: &mut V) {
    process_nodes(d, &mut |name, node| {
        if name == "background" {
            if let Some(f) = node.get_mut("fields") {
                f.set("filename", V::Str("Controller/Panel/Stash/V2/Classic_StashPanelBG_Expanded".into()));
            }
            if let Some(r) = frect(node) {
                mv(r, -285 - 81 - 2 - 120, 17 - 293 + 100);
            }
        }
        if matches!(name, "gold_amount" | "gold_withdraw") {
            if let Some(r) = frect(node) {
                mv(r, -476 - 280, -1404 + 30);
            }
        }
        if name == "gold_max" {
            if let Some(r) = frect(node) {
                mv(r, -476 + 927, -1404 - 90 + 25);
            }
        }
        if name == "grid" {
            if let Some(r) = frect(node) {
                set_xy(r, -285 + 9, 119);
            }
        }
        true
    });
}

fn controller_bank_expansion(d: &mut V, tabs: &str) {
    let merge = tabs == "merge";
    let (ox, oy) = (-368, -176);
    let bg = "Controller/Panel/Stash/V2/BasicStash_Expanded_Controller";
    process_nodes(d, &mut |name, node| {
        if matches!(name, "PreviousSeasonToggleDisplay" | "PreviousLadderSeasonBankTabs") {
            return false;
        }
        let has_f = node.get("fields").is_some_and(V::is_obj);
        if merge && matches!(name, "advancedstash_materials" | "advancedstash_runes") {
            node.set("children", V::Arr(vec![]));
        }
        if merge && name == "advancedstash_gems" {
            node.set("children", V::Arr(merged_slots(33 + ox, 119 + oy)));
        }
        if !merge && matches!(name, "advancedstash_gems" | "advancedstash_materials" | "advancedstash_runes") {
            shift_children(node, CTRL_SHIFT);
        }
        if name == "advancedstash_horadriccube" && has_f {
            let r = ensure_rect(node);
            if merge {
                set_xy(r, 0, 0);
            } else {
                mv(r, CTRL_SHIFT.0, CTRL_SHIFT.1);
            }
        }
        if merge && has_f {
            for (n, (x, y)) in [
                ("horadriccube_grid", (581 + ox, 568 + oy)),
                ("horadriccube_cover", (582 + ox, 569 + oy)),
                ("convert", (412 + ox, 707 + oy)),
            ] {
                if name == n {
                    set_xy(ensure_rect(node), x, y);
                }
            }
        }
        if name == "BankExpansionLayout" && has_f {
            let f = fields(node).unwrap();
            if f.get("backgroundFile").is_some_and(V::truthy) {
                let mut m = vec![
                    ("Controller/Panel/Stash/V2/StashPanelBGPersonal".to_string(), bg.to_string()),
                    ("Controller/Panel/Stash/V2/StashPanelBGShared".to_string(), bg.to_string()),
                ];
                for t in TABS {
                    m.push((
                        format!("Controller/Panel/Stash/V2/AdditionalStash/AdvancedStash_{t}_Console"),
                        if merge {
                            "Controller/Panel/Stash/V2/AdvancedStash_Expanded_Controller".to_string()
                        } else {
                            format!("Controller/Panel/Stash/V2/SPTuned_Stash_{t}_Controller")
                        },
                    ));
                }
                map_bg(f, &m);
            }
        }
        if name == "background" {
            if let Some(f) = node.get_mut("fields") {
                f.set("filename", V::Str(bg.into()));
            }
            if let Some(r) = frect(node) {
                mv(r, -285 - 81, 17 - 293);
            }
        }
        let xy = match name {
            "gold_withdraw" => Some((-220, -140)),
            "gold_amount" => Some((-220 + 39, -140 - 8)),
            "gold_max" => Some((905, -150)),
            _ => None,
        };
        if let Some((x, y)) = xy {
            if let Some(r) = frect(node) {
                set_xy(r, x, y);
            }
        }
        if name == "grid" {
            if let Some(cc) = node.get_mut("fields").and_then(|f| f.get_mut("cellCount")) {
                set_cells(cc);
            }
            if let Some(r) = frect(node) {
                set_xy(r, -276, 119);
            }
        }
        if name == "BankTabs" {
            if let Some(r) = frect(node) {
                mv(r, -300, 10);
            }
            if let Some(f) = node.get_mut("fields") {
                f.set("tabLeftIndicatorPosition", V::obj(&[("x", V::Int(-42)), ("y", V::Int(-2))]));
                f.set("tabRightIndicatorPosition", V::obj(&[("x", V::Int(1135 + 300)), ("y", V::Int(-2))]));
                if merge {
                    drop_tabs(f);
                }
            }
        }
        if name == "StashNavigation" {
            if let Some(r) = rect(node) {
                set_xy(r, -166, 1490);
            }
        }
        true
    });
}

fn cube_panel(d: &mut V, controller: bool) {
    if let Some(V::Arr(a)) = d.get_mut("children") {
        for c in a.iter_mut() {
            let name = c.get("name").and_then(V::as_str).unwrap_or("").to_string();
            let Some(f) = c.get_mut("fields") else { continue };
            if name == "grid" {
                if !controller {
                    if let Some(cc) = f.get_mut("cellCount") {
                        cc.set("x", V::Int(CUBE_GRID_X));
                        cc.set("y", V::Int(4));
                    }
                }
                if let Some(r) = f.get_mut("rect") {
                    mv(r, if controller { -142 } else { -144 }, 0);
                }
            }
            if name == "background" {
                f.set(
                    "filename",
                    V::Str(
                        if controller { "Controller/Panel/HoradricCube/V2/HoradricCubeBG_Expanded" } else { "PANEL\\Horadric_Cube\\HoradricCube_BG_Expanded" }
                            .into(),
                    ),
                );
            }
        }
    }
}

fn cube_bank(d: &mut V, controller: bool) {
    if let Some(g) = find_node(d, "horadriccube_grid") {
        if let Some(cc) = fields(g).and_then(|f| f.get_mut("cellCount")).filter(|c| c.is_obj()) {
            cc.set("x", V::Int(CUBE_GRID_X));
        }
    }
    if let Some(f) = fields(d) {
        if matches!(f.get("backgroundFile"), Some(V::Arr(_))) {
            let (old, new) = if controller {
                ("Controller/Panel/Stash/V2/AdvancedStash_Expanded_Controller", "Controller/Panel/Stash/V2/AdvancedStash_Expanded_Cube_Controller")
            } else {
                ("PANEL\\Stash\\AdvancedStash_Expanded", "PANEL\\Stash\\AdvancedStash_Expanded_Cube")
            };
            map_bg(f, &[(old.to_string(), new.to_string())]);
        }
    }
}

const LAYOUTS_STASH: [&str; 7] = [
    "_profilehd.json",
    "_profilelv.json",
    "bankoriginallayouthd.json",
    "bankexpansionlayouthd.json",
    "controller/controlleroverlayhd.json",
    "controller/bankoriginallayouthd.json",
    "controller/bankexpansionlayouthd.json",
];
const LAYOUTS_CUBE: [&str; 4] =
    ["horadriccubelayouthd.json", "controller/horadriccubelayouthd.json", "bankexpansionlayouthd.json", "controller/bankexpansionlayouthd.json"];

pub fn managed_layouts() -> Vec<&'static str> {
    let mut out: Vec<&str> = LAYOUTS_STASH.to_vec();
    for n in LAYOUTS_CUBE {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// (path under data/global/ui/layouts/, json bytes).
pub fn layouts(data_root: &Path, stash_on: bool, tabs: &str, cube_on: bool) -> Res<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    for n in managed_layouts() {
        if !((stash_on && LAYOUTS_STASH.contains(&n)) || (cube_on && LAYOUTS_CUBE.contains(&n))) {
            continue;
        }
        let bytes = vanilla(data_root, &format!("global/ui/layouts/{n}"))?;
        let text = String::from_utf8(bytes).map_err(|_| format!("{n} is not UTF-8"))?;
        let mut d = ljson::loads(&text).map_err(|e| format!("{n}: {e}"))?;
        let ctrl = n.starts_with("controller/");
        let base = n.rsplit('/').next().unwrap();
        if stash_on {
            match base {
                "_profilehd.json" => profile_hd(&mut d),
                "_profilelv.json" => profile_lv(&mut d),
                "controlleroverlayhd.json" => controller_overlay(&mut d),
                "bankoriginallayouthd.json" if ctrl => controller_bank_original(&mut d),
                "bankoriginallayouthd.json" => bank_original(&mut d),
                "bankexpansionlayouthd.json" if ctrl => controller_bank_expansion(&mut d, tabs),
                "bankexpansionlayouthd.json" => bank_expansion(&mut d, tabs),
                _ => {}
            }
        }
        if cube_on {
            match base {
                "horadriccubelayouthd.json" => cube_panel(&mut d, ctrl),
                "bankexpansionlayouthd.json" => cube_bank(&mut d, ctrl),
                _ => {}
            }
        }
        out.push((n.to_string(), ljson::dumps(&d).into_bytes()));
    }
    Ok(out)
}
