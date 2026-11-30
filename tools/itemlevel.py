"""Item level part: show the item level in item names, e.g. "Mancatcher (82)".

Port of olegbl's Show Item Level (Nexus D2R mod 174, d2rmm.mods/ShowItemLevel):
the game prints the level for every item type whose ShowLevel column is 1
(weapons.txt, armor.txt, misc.txt). Display only; drops are unchanged.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from tables import header  # noqa: E402

SWITCHES = ("weapons", "armor", "jewelry", "charms", "jewels")
MISC_CODES = {"jewelry": ("amu", "rin"), "charms": ("cm1", "cm2", "cm3"), "jewels": ("jew",)}


def _show(rows, pick):
    h = header(rows)
    sl, code = h["ShowLevel"], h["code"]
    n = 0
    for r in rows[1:]:
        if r[code] and pick(r, h) and r[sl] != "1":
            r[sl] = "1"
            n += 1
    return n


def apply(tables, opts):
    """Mutates weapons / armor / misc rows in place (only those the switches need). Returns change lines."""
    log = []
    if opts.get("weapons"):
        # throwing potions (gas / oil) stay as they are
        n = _show(tables["weapons"], lambda r, h: r[h["type"]] != "tpot")
        log.append(f"weapons: {n} item types show their level")
    if opts.get("armor"):
        n = _show(tables["armor"], lambda r, h: True)
        log.append(f"armor: {n} item types show their level")
    codes = {c for k, cs in MISC_CODES.items() if opts.get(k) for c in cs}
    if codes:
        n = _show(tables["misc"], lambda r, h: r[h["code"]] in codes)
        log.append(f"misc: {n} item types show their level ({', '.join(sorted(codes))})")
    return log


def needed(opts):
    out = [t for t in ("weapons", "armor") if opts.get(t)]
    if any(opts.get(k) for k in MISC_CODES):
        out.append("misc")
    return out
