"""Stash and cube parts: bigger stash tabs (16x13) and a bigger Horadric Cube (6x4).

Ports of olegbl's Expanded Stash 1.16 (Nexus D2R mod 173) and Expanded Cube 1.5
(mod 189), from d2rmm.mods (MIT). D2R's tab count is fixed in the game, so tabs get
bigger instead of more numerous. Changes inventory.txt, the stash / cube UI layouts
(keyboard and controller) and adds background sprites (assets/olegbl/).

advanced_tabs:
  keep   the 3.x Gems / Materials / Runes tabs stay as they are; their vanilla art is
         placed on the bigger panel (sprites composed at build time from the game's own)
  merge  olegbl's layout: everything from the three tabs on one page

Save safety: items placed in the extra space live outside the vanilla grid. Opening
the save without this part (vanilla game, or the part switched off) can lose them.

tuner/src/build/stash.rs is the Rust port; output must stay byte-identical.
"""
import os
import struct
import sys
import zlib

sys.path.insert(0, os.path.dirname(__file__))
import ljson  # noqa: E402
from ljson import Raw  # noqa: E402
from tables import header  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "assets", "olegbl")
TAB_MODES = ("keep", "merge")
TABS = ("Gems", "Consumables", "Runes")          # 3.x advanced tabs (Consumables = Materials)

STASH_ROWS = ("Bank Page 1", "Bank Page2", "Big Bank Page 1", "Big Bank Page2")
CUBE_ROWS = ("Transmogrify Box Page 1", "Transmogrify Box2")
STASH_GRID = (16, 13)
CUBE_GRID_X = 6

# --- sprite geometry, full resolution (x, y, w, h); .lowend sprites use every value // 2
# cube box cut from Expanded Cube's advanced tab art, and where it sits on each panel
PATCHES = {
    "cube_box": ((408, 762, 637, 440), (202, 379, 322, 224)),
    "stash_cube": ((525, 426, 639, 442), (261, 211, 323, 225)),
    "stash_cube_controller": ((558, 545, 639, 442), (278, 270, 323, 225)),
}
CUBE_BOX_CONTROLLER = (68, -182)       # cube box offset from the keyboard to the controller advanced tab
# keep mode: vanilla advanced tab art moved onto the expanded panel
# fill = inside the gold border of the expanded grid; blank = empty texture on olegbl's page
KBD = {"fill": (58, 177, 1569, 1273), "blank": (880, 500, 720, 400),
       "crop": (65, 212, 1032, 1228), "dest": (327, 212)}
CTRL = {"fill": (91, 295, 1569, 1274), "blank": (930, 645, 360, 340),
        "crop": (116, 14, 1072, 1273), "dest": (339, 295)}
KBD_SHIFT = (262, 0)       # = dest - crop
CTRL_SHIFT = (-143, 5)     # + background origin change (-2,100) -> (-368,-176)

P_STASH = "global/ui/panel/stash/"
P_CTRL = "global/ui/controller/panel/stash/v2/"
P_CUBE = "global/ui/panel/horadric_cube/"
P_CTRL_CUBE = "global/ui/controller/panel/horadriccube/v2/"
P_ADD = "global/ui/panel/stash/additionalstash/"
P_CTRL_ADD = "global/ui/controller/panel/stash/v2/additionalstash/"


# ----------------------------------------------------------------- sprites
class Sprite:
    """D2R .sprite (SpA1, one frame of raw RGBA after a 40-byte header)."""

    def __init__(self, head, w, h, px):
        self.head, self.w, self.h, self.px = head, w, h, px

    @classmethod
    def parse(cls, data):
        if data[:4] != b"SpA1":
            raise ValueError("not a SpA1 sprite")
        w, h = struct.unpack_from("<II", data, 8)
        px = bytearray(data[40:40 + w * h * 4])
        if len(px) != w * h * 4:
            raise ValueError("sprite is truncated")
        return cls(bytes(data[:40]), w, h, px)

    def to_bytes(self):
        return self.head + bytes(self.px)

    def copy(self):
        return Sprite(self.head, self.w, self.h, bytearray(self.px))

    def crop(self, x, y, w, h):
        head = bytearray(self.head)
        struct.pack_into("<HII", head, 6, w, w, h)
        out = Sprite(bytes(head), w, h, bytearray(w * h * 4))
        out.blit(self, x, y, w, h, 0, 0)
        return out

    def blit(self, src, sx, sy, w, h, dx, dy):
        """Copy src's (sx, sy, w, h) to (dx, dy), clipped to both sprites."""
        if dx < 0:
            sx, w, dx = sx - dx, w + dx, 0
        if dy < 0:
            sy, h, dy = sy - dy, h + dy, 0
        if sx < 0:
            dx, w, sx = dx - sx, w + sx, 0
        if sy < 0:
            dy, h, sy = dy - sy, h + sy, 0
        w = min(w, self.w - dx, src.w - sx)
        h = min(h, self.h - dy, src.h - sy)
        if w <= 0 or h <= 0:
            return
        for r in range(h):
            s = ((sy + r) * src.w + sx) * 4
            d = ((dy + r) * self.w + dx) * 4
            self.px[d:d + w * 4] = src.px[s:s + w * 4]

    def fill_mirrored(self, src, sx, sy, sw, sh, x, y, w, h):
        """Cover (x, y, w, h) with src's (sx, sy, sw, sh) tiled mirror-wise (no seams)."""
        w = min(w, self.w - x)
        h = min(h, self.h - y)
        rows = {}
        for r in range(h):
            m = r % (2 * sh)
            pr = m if m < sh else 2 * sh - 1 - m
            if pr not in rows:
                o = ((sy + pr) * src.w + sx) * 4
                fwd = bytes(src.px[o:o + sw * 4])
                bwd = b"".join(fwd[i:i + 4] for i in range(len(fwd) - 4, -1, -4))
                cyc = fwd + bwd
                rows[pr] = (cyc * (w // (2 * sw) + 1))[:w * 4]
            d = ((y + r) * self.w + x) * 4
            self.px[d:d + w * 4] = rows[pr]


def _scale(t, lowend):
    return tuple(v // 2 for v in t) if lowend else tuple(t)


def asset(rel):
    p = os.path.join(ASSETS, rel + ".z")
    try:
        with open(p, "rb") as f:
            return zlib.decompress(f.read())
    except OSError:
        sys.exit(f"stash: missing {p} (part of the repo; git pull)")


def asset_sprite(rel):
    return Sprite.parse(asset(rel))


def vanilla(data_root, rel):
    p = os.path.join(data_root, *rel.split("/"))
    try:
        with open(p, "rb") as f:
            return f.read()
    except OSError:
        sys.exit(f"stash/cube: missing {p}. Extract it from the game: tools/casc_extract.py "
                 '--filter "ui/layouts/" --filter "additionalstash/" (see README)')


def _with_cube_box(tab, lowend, offset):
    """Paste Expanded Cube's wide cube box; offset (0, 0) = where it sits on the keyboard tab."""
    box = asset_sprite("patches/cube_box" + (".lowend" if lowend else "") + ".sprite")
    x, y, _, _ = PATCHES["cube_box"][1 if lowend else 0]
    ox, oy = _scale(offset, lowend)
    out = tab.copy()
    out.blit(box, 0, 0, box.w, box.h, x + ox, y + oy)
    return out


def _tab_composite(base, blank, tab, geo, lowend):
    out = base.copy()
    bx, by, bw, bh = _scale(geo["blank"], lowend)
    out.fill_mirrored(blank, bx, by, bw, bh, *_scale(geo["fill"], lowend))
    cx, cy, cw, ch = _scale(geo["crop"], lowend)
    out.blit(tab, cx, cy, cw, ch, *_scale(geo["dest"], lowend))
    return out


def sprites(data_root, stash_on, tabs, cube_on):
    """{path under data/hd/: sprite bytes} for the enabled parts."""
    out = {}
    hd = os.path.join(data_root, "hd")
    for lo in ("", ".lowend"):
        low = bool(lo)
        if stash_on:
            for p in (P_STASH + "BasicStash_Expanded", P_CTRL + "BasicStash_Expanded_Controller",
                      P_CTRL + "classic_stashpanelbg_expanded"):
                out[p + lo + ".sprite"] = asset("ExpandedStash/" + p + lo + ".sprite")
            if tabs == "merge":
                for p, patch, cube_name in (
                        (P_STASH + "AdvancedStash_Expanded", "stash_cube", P_STASH + "AdvancedStash_Expanded_Cube"),
                        (P_CTRL + "AdvancedStash_Expanded_Controller", "stash_cube_controller",
                         P_CTRL + "AdvancedStash_Expanded_Cube_Controller")):
                    img = asset("ExpandedStash/" + p + lo + ".sprite")
                    if cube_on:      # Expanded Cube's _Cube variant = the same page with the wide cube box
                        s = Sprite.parse(img)
                        box = asset_sprite("patches/" + patch + lo + ".sprite")
                        x, y, _, _ = PATCHES[patch][1 if low else 0]
                        s.blit(box, 0, 0, box.w, box.h, x, y)
                        out[cube_name + lo + ".sprite"] = s.to_bytes()
                    else:
                        out[p + lo + ".sprite"] = img
            else:
                kb = asset_sprite("ExpandedStash/" + P_STASH + "BasicStash_Expanded" + lo + ".sprite")
                kblank = asset_sprite("ExpandedStash/" + P_STASH + "AdvancedStash_Expanded" + lo + ".sprite")
                cb = asset_sprite("ExpandedStash/" + P_CTRL + "BasicStash_Expanded_Controller" + lo + ".sprite")
                cblank = asset_sprite("ExpandedStash/" + P_CTRL + "AdvancedStash_Expanded_Controller" + lo + ".sprite")
                for t in TABS:
                    tab = Sprite.parse(vanilla(hd, P_ADD + f"panel_additionalstash_{t.lower()}{lo}.sprite"))
                    if cube_on:
                        tab = _with_cube_box(tab, low, (0, 0))
                    out[P_STASH + f"SPTuned_Stash_{t}{lo}.sprite"] = \
                        _tab_composite(kb, kblank, tab, KBD, low).to_bytes()
                    ctab = Sprite.parse(vanilla(hd, P_CTRL_ADD + f"advancedstash_{t.lower()}_console{lo}.sprite"))
                    if cube_on:
                        ctab = _with_cube_box(ctab, low, CUBE_BOX_CONTROLLER)
                    out[P_CTRL + f"SPTuned_Stash_{t}_Controller{lo}.sprite"] = \
                        _tab_composite(cb, cblank, ctab, CTRL, low).to_bytes()
        if cube_on:
            for p in (P_CUBE + "horadriccube_bg_expanded", P_CTRL_CUBE + "horadriccubebg_expanded",
                      P_ADD + "HoradricCubeCover"):
                out[p + lo + ".sprite"] = asset("ExpandedCube/" + p + lo + ".sprite")
            if not stash_on:      # the vanilla advanced tabs get the wide cube box
                for t in TABS:
                    k = P_ADD + f"panel_additionalstash_{t.lower()}{lo}.sprite"
                    out[k] = _with_cube_box(Sprite.parse(vanilla(hd, k)), low,
                                            (0, 0)).to_bytes()
                    k = P_CTRL_ADD + f"advancedstash_{t.lower()}_console{lo}.sprite"
                    out[k] = _with_cube_box(Sprite.parse(vanilla(hd, k)), low, CUBE_BOX_CONTROLLER).to_bytes()
    return out


def managed_sprites():
    """Every sprite path these parts can write (stale ones are removed)."""
    names = [P_STASH + "BasicStash_Expanded", P_CTRL + "BasicStash_Expanded_Controller",
             P_CTRL + "classic_stashpanelbg_expanded", P_STASH + "AdvancedStash_Expanded",
             P_CTRL + "AdvancedStash_Expanded_Controller", P_STASH + "AdvancedStash_Expanded_Cube",
             P_CTRL + "AdvancedStash_Expanded_Cube_Controller",
             P_CUBE + "horadriccube_bg_expanded", P_CTRL_CUBE + "horadriccubebg_expanded",
             P_ADD + "HoradricCubeCover"]
    for t in TABS:
        names += [P_STASH + f"SPTuned_Stash_{t}", P_CTRL + f"SPTuned_Stash_{t}_Controller",
                  P_ADD + f"panel_additionalstash_{t.lower()}", P_CTRL_ADD + f"advancedstash_{t.lower()}_console"]
    return [n + lo + ".sprite" for n in names for lo in ("", ".lowend")]


# ----------------------------------------------------------------- tables
def apply_inventory(rows, stash_on, cube_on):
    h = header(rows)
    log = []
    for r in rows[1:]:
        if stash_on and r[0] in STASH_ROWS:
            r[h["gridX"]], r[h["gridY"]] = str(STASH_GRID[0]), str(STASH_GRID[1])
            log.append(r[0])
        if cube_on and r[0] in CUBE_ROWS:
            r[h["gridX"]] = str(CUBE_GRID_X)
            log.append(r[0])
    return log


# ----------------------------------------------------------------- layouts
def process_nodes(node, handler):
    """olegbl's processNodes: handler(name, node) -> False drops the node."""
    if not isinstance(node, dict):
        return True
    if not handler(node.get("name"), node):
        return False
    ch = node.get("children")
    if isinstance(ch, list):
        node["children"] = [c for c in ch if process_nodes(c, handler)]
    return True


def find_node(node, name):
    if not isinstance(node, dict):
        return None
    if node.get("name") == name:
        return node
    for c in node.get("children") or []:
        r = find_node(c, name)
        if r is not None:
            return r
    return None


def _rect(node):
    """fields.rect if it is an object, else None."""
    f = node.get("fields")
    r = f.get("rect") if isinstance(f, dict) else None
    return r if isinstance(r, dict) else None


def _ensure_rect(node):
    f = node["fields"]
    if not isinstance(f.get("rect"), dict):
        f["rect"] = {}
    return f["rect"]


def _move(rect, dx, dy):
    if isinstance(rect.get("x"), int) and not isinstance(rect.get("x"), bool):
        rect["x"] += dx
    if isinstance(rect.get("y"), int) and not isinstance(rect.get("y"), bool):
        rect["y"] += dy


def _shift_children(node, dx, dy):
    for c in node.get("children") or []:
        r = _rect(c) if isinstance(c, dict) else None
        if r is not None:
            _move(r, dx, dy)


GEMS = ["gcw", "gfw", "gsw", "glw", "gpw", "gcg", "gfg", "gsg", "glg", "gpg", "gcr", "gfr", "gsr", "glr", "gpr",
        "gcy", "gfy", "gsy", "gly", "gpy", "gcv", "gfv", "gsv", "gzv", "gpv", "gcb", "gfb", "gsb", "glb", "gpb",
        "skc", "skf", "sku", "skl", "skz"]


def _slot(code, w, h, x, y):
    return {"type": "AdvancedStashSlotWidget", "name": code,
            "fields": {"rect": {"width": w, "height": h, "x": x, "y": y}, "itemCode": code}}


def merged_slots(ox, oy):
    """olegbl's one-page advanced stash; (ox, oy) moves the whole page."""
    out = []
    x, y = 100 + ox, 911 + oy
    out += [_slot(c, 98, 98, x + (i // 5) * 100, y + (i % 5) * 100) for i, c in enumerate(GEMS)]
    x = 890 + ox
    out += [_slot(f"r{i + 1:02d}", 98, 98, x + ((i % 7) + (1 if i >= 28 else 0)) * 100, y + (i // 7) * 100)
            for i in range(33)]
    y = 197 + oy
    out += [_slot(c, 98, 196, 100 + ox + i * 100, y) for i, c in enumerate(["ua1", "ua2", "ua3", "ua4", "ua5"])]
    out += [_slot(c, 98, 196, 630 + ox + i * 100, y) for i, c in enumerate(["pk1", "pk2", "pk3"])]
    out += [_slot(c, 98, 98, 960 + ox, y + i * 100) for i, c in enumerate(["rvs", "rvl"])]
    out += [_slot(c, 98, 98, 1090 + ox + i * 100, y) for i, c in enumerate(["xa1", "xa2", "xa3", "xa4", "xa5"])]
    out += [_slot(c, 98, 98, 1090 + ox + i * 100, y + 100) for i, c in enumerate(["toa", "tes", "ceh", "bet", "fed"])]
    out += [_slot(c, 98, 98, 1290 + ox + i * 100, y + 200) for i, c in enumerate(["dhn", "bey", "mbr"])]
    return out


def _drop_tabs(f):
    """Hide the gems and runes tabs (the materials tab shows the merged page)."""
    ts = f["textStrings"]
    idx = [i for i in (ts.index("@gems") if "@gems" in ts else -1,
                       ts.index("@runes") if "@runes" in ts else -1) if i != -1]
    f["tabCount"] -= len(idx)
    for k in ("inactiveFrames", "activeFrames", "disabledFrames", "textStrings"):
        f[k] = [v for i, v in enumerate(f[k]) if i not in idx]


def _map_bg(f, mapping):
    f["backgroundFile"] = [mapping.get(v, v) if isinstance(v, str) else v for v in f["backgroundFile"]]


def profile_hd(d):
    d["LeftPanelRect_ExpandedStash"] = {"x": 236, "y": -651, "width": 1687, "height": 1507}
    d["PanelClickCatcherRect_ExpandedStash"] = {"x": 0, "y": 0, "width": 1687, "height": 1507}
    d["LeftHingeRect"] = {"x": -261, "y": 630}


def profile_lv(d):
    d["LeftPanelRect_ExpandedStash"] = {"x": 0, "y": -856, "width": 1687, "height": 1507, "scale": Raw("1.16")}


def bank_original(d):
    def h(name, node):
        f = node.get("fields")
        if name == "BankOriginalLayout" and isinstance(f, dict):
            f["rect"] = "$LeftPanelRect_ExpandedStash"
        if name == "grid":
            f["cellCount"]["x"], f["cellCount"]["y"] = STASH_GRID
            r = _rect(node)
            if r is not None:
                r["x"] -= 229
                r["y"] -= 572
        if name == "click_catcher" and isinstance(f, dict):
            f["rect"] = "$PanelClickCatcherRect_ExpandedStash"
        if name == "background" and isinstance(f, dict):
            f["filename"] = "PANEL\\Stash\\BasicStash_Expanded"
            f["rect"] = {"x": 0, "y": 0}
        r = _rect(node)
        if name == "gold_amount" and r is not None:
            r["x"], r["y"] = 136, 77
        if name == "gold_withdraw" and r is not None:
            r["x"], r["y"] = 76, 74
        if name == "title" and isinstance(f, dict) and f.get("rect"):
            f["rect"] = {"x": Raw("353.5"), "y": 64, "width": 972, "height": 71}
        if name == "close" and r is not None:
            r["x"] += 525
        return True
    process_nodes(d, h)


def bank_expansion(d, tabs):
    merge = tabs == "merge"
    bg = "PANEL\\Stash\\BasicStash_Expanded"

    def h(name, node):
        if name in ("PreviousSeasonToggleDisplay", "PreviousLadderSeasonBankTabs", "title"):
            return False
        f = node.get("fields")
        if merge and name in ("advancedstash_materials", "advancedstash_runes"):
            node["children"] = []
        if merge and name == "advancedstash_gems":
            node["children"] = merged_slots(0, 0)
        if not merge and name in ("advancedstash_gems", "advancedstash_materials", "advancedstash_runes",
                                  "advancedstash_horadriccube"):
            _shift_children(node, *KBD_SHIFT)
        if merge and isinstance(f, dict):
            for n, (x, y) in (("horadriccube_grid", (551, 450)), ("horadriccube_cover", (552, 451)),
                              ("convert", (382, 589))):
                if name == n:
                    r = _ensure_rect(node)
                    r["x"], r["y"] = x, y
        if name == "BankExpansionLayout" and isinstance(f, dict) and f.get("backgroundFile"):
            m = {"PANEL\\Stash\\StashPanel_BG_Personal": bg, "PANEL\\Stash\\StashPanel_BG_Shared": bg}
            for t in TABS:
                m[f"PANEL\\Stash\\AdditionalStash\\PANEL_AdditionalStash_{t}"] = \
                    "PANEL\\Stash\\AdvancedStash_Expanded" if merge else f"PANEL\\Stash\\SPTuned_Stash_{t}"
            _map_bg(f, m)
        if name == "grid" and isinstance(f, dict):
            if not isinstance(f.get("cellCount"), dict):
                f["cellCount"] = {}
            f["cellCount"]["x"], f["cellCount"]["y"] = STASH_GRID
            _move(_ensure_rect(node), -37 + 6, -58 + 16)
        if name == "background" and isinstance(f, dict):
            f["filename"] = bg
        if name == "BankTabs" and isinstance(f, dict):
            _move(_ensure_rect(node), -30 - 2, -56 + 18)
            f["tabSize"] = {"x": 197, "y": 75}
            f["tabPadding"] = {"x": 0, "y": 0}
            if merge:
                _drop_tabs(f)
        r = _rect(node)
        if name == "gold_amount" and r is not None:
            r["x"], r["y"] = 1254 + 60, 61
        if name == "gold_withdraw" and r is not None:
            r["x"], r["y"] = 1254, 58
        if name == "StashNavigation" and r is not None:
            r["x"], r["y"] = 129, 37
        return True
    process_nodes(d, h)


def controller_overlay(d):
    for c in d["children"]:
        if c.get("name") == "Anchor":
            for s in c["children"]:
                if s.get("name") == "ControllerCursorBounds":
                    s["fields"].pop("fitToParent", None)
                    s["fields"]["rect"] = {"x": -285, "y": 0, "width": 2880 + 285, "height": 1763}


def controller_bank_original(d):
    def h(name, node):
        f = node.get("fields")
        if name == "background":
            f["filename"] = "Controller/Panel/Stash/V2/Classic_StashPanelBG_Expanded"
            _move(f["rect"], -285 - 81 - 2 - 120, 17 - 293 + 100)
        if name in ("gold_amount", "gold_withdraw"):
            _move(f["rect"], -476 - 280, -1404 + 30)
        if name == "gold_max":
            _move(f["rect"], -476 + 927, -1404 - 90 + 25)
        if name == "grid":
            f["rect"]["x"], f["rect"]["y"] = -285 + 9, 119
        return True
    process_nodes(d, h)


def controller_bank_expansion(d, tabs):
    merge = tabs == "merge"
    ox, oy = -368, -176               # olegbl's CONTROLLER_PANEL_OFFSET
    bg = "Controller/Panel/Stash/V2/BasicStash_Expanded_Controller"

    def h(name, node):
        if name in ("PreviousSeasonToggleDisplay", "PreviousLadderSeasonBankTabs"):
            return False
        f = node.get("fields")
        if merge and name in ("advancedstash_materials", "advancedstash_runes"):
            node["children"] = []
        if merge and name == "advancedstash_gems":
            node["children"] = merged_slots(33 + ox, 119 + oy)
        if not merge and name in ("advancedstash_gems", "advancedstash_materials", "advancedstash_runes"):
            _shift_children(node, *CTRL_SHIFT)
        if name == "advancedstash_horadriccube" and isinstance(f, dict):
            r = _ensure_rect(node)
            if merge:
                r["x"], r["y"] = 0, 0
            else:
                _move(r, *CTRL_SHIFT)
        if merge and isinstance(f, dict):
            for n, (x, y) in (("horadriccube_grid", (581 + ox, 568 + oy)), ("horadriccube_cover", (582 + ox, 569 + oy)),
                              ("convert", (412 + ox, 707 + oy))):
                if name == n:
                    r = _ensure_rect(node)
                    r["x"], r["y"] = x, y
        if name == "BankExpansionLayout" and isinstance(f, dict) and f.get("backgroundFile"):
            m = {"Controller/Panel/Stash/V2/StashPanelBGPersonal": bg, "Controller/Panel/Stash/V2/StashPanelBGShared": bg}
            for t in TABS:
                m[f"Controller/Panel/Stash/V2/AdditionalStash/AdvancedStash_{t}_Console"] = (
                    "Controller/Panel/Stash/V2/AdvancedStash_Expanded_Controller" if merge
                    else f"Controller/Panel/Stash/V2/SPTuned_Stash_{t}_Controller")
            _map_bg(f, m)
        if name == "background":
            f["filename"] = bg
            _move(f["rect"], -285 - 81, 17 - 293)
        if name == "gold_withdraw":
            f["rect"]["x"], f["rect"]["y"] = -220, -140
        if name == "gold_amount":
            f["rect"]["x"], f["rect"]["y"] = -220 + 39, -140 - 8
        if name == "gold_max":
            f["rect"]["x"], f["rect"]["y"] = 905, -150
        if name == "grid":
            f["cellCount"]["x"], f["cellCount"]["y"] = STASH_GRID
            f["rect"]["x"], f["rect"]["y"] = -276, 119
        if name == "BankTabs":
            _move(f["rect"], -300, 10)
            f["tabLeftIndicatorPosition"] = {"x": -42, "y": -2}
            f["tabRightIndicatorPosition"] = {"x": 1135 + 300, "y": -2}
            if merge:
                _drop_tabs(f)
        r = _rect(node)
        if name == "StashNavigation" and r is not None:
            r["x"], r["y"] = -166, 1490
        return True
    process_nodes(d, h)


def cube_panel(d, controller):
    for c in d["children"]:
        if c.get("name") == "grid":
            if controller:
                c["fields"]["rect"]["x"] -= 142
            else:
                c["fields"]["cellCount"]["x"], c["fields"]["cellCount"]["y"] = CUBE_GRID_X, 4
                c["fields"]["rect"]["x"] -= 144
        if c.get("name") == "background":
            c["fields"]["filename"] = ("Controller/Panel/HoradricCube/V2/HoradricCubeBG_Expanded" if controller
                                       else "PANEL\\Horadric_Cube\\HoradricCube_BG_Expanded")


def cube_bank(d, controller):
    g = find_node(d, "horadriccube_grid")
    if g is not None and isinstance(g.get("fields"), dict) and isinstance(g["fields"].get("cellCount"), dict):
        g["fields"]["cellCount"]["x"] = CUBE_GRID_X
    f = d.get("fields")
    if isinstance(f, dict) and isinstance(f.get("backgroundFile"), list):
        old = ("Controller/Panel/Stash/V2/AdvancedStash_Expanded_Controller" if controller
               else "PANEL\\Stash\\AdvancedStash_Expanded")
        new = ("Controller/Panel/Stash/V2/AdvancedStash_Expanded_Cube_Controller" if controller
               else "PANEL\\Stash\\AdvancedStash_Expanded_Cube")
        _map_bg(f, {old: new})


LAYOUTS_STASH = ("_profilehd.json", "_profilelv.json", "bankoriginallayouthd.json", "bankexpansionlayouthd.json",
                 "controller/controlleroverlayhd.json", "controller/bankoriginallayouthd.json",
                 "controller/bankexpansionlayouthd.json")
LAYOUTS_CUBE = ("horadriccubelayouthd.json", "controller/horadriccubelayouthd.json", "bankexpansionlayouthd.json",
                "controller/bankexpansionlayouthd.json")


def managed_layouts():
    return list(dict.fromkeys(LAYOUTS_STASH + LAYOUTS_CUBE))


def layouts(data_root, stash_on, tabs, cube_on):
    """{path under data/global/ui/layouts/: json bytes}."""
    names = [n for n in managed_layouts()
             if (stash_on and n in LAYOUTS_STASH) or (cube_on and n in LAYOUTS_CUBE)]
    out = {}
    for n in names:
        d = ljson.loads(vanilla(data_root, "global/ui/layouts/" + n).decode("utf-8"))
        ctrl = n.startswith("controller/")
        base = n.split("/")[-1]
        if stash_on:
            if base == "_profilehd.json":
                profile_hd(d)
            elif base == "_profilelv.json":
                profile_lv(d)
            elif base == "controlleroverlayhd.json":
                controller_overlay(d)
            elif base == "bankoriginallayouthd.json":
                (controller_bank_original if ctrl else bank_original)(d)
            elif base == "bankexpansionlayouthd.json":
                (controller_bank_expansion(d, tabs) if ctrl else bank_expansion(d, tabs))
        if cube_on:
            if base == "horadriccubelayouthd.json":
                cube_panel(d, ctrl)
            elif base == "bankexpansionlayouthd.json":
                cube_bank(d, ctrl)
        out[n] = ljson.dumps(d).encode("utf-8")
    return out
