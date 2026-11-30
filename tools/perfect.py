"""Perfect rolls part: every item property rolls its maximum value.

Port of olegbl's Perfect Drops (Nexus D2R mod 182, d2rmm.mods/PerfectDrops).
For every property with a min/max range the min is raised to the max, so the
game's roll always lands on the top value. Properties whose min/max mean
something else stay as they are (EXCLUDE: skill charges, chance-to-cast,
random class/skill picks, and damage ranges that are rolled on every hit).

Tables, each behind its own switch:
  unique        uniqueitems.txt  prop1..12
  set           setitems.txt     prop1..9 and the partial-set bonuses aprop1a..5b
  magic_rare    magicprefix.txt / magicsuffix.txt  mod1..3 (+ affix tiers)
  superior      qualityitems.txt mod1..2
  runeword      runes.txt        T1Code1..7
  crafted       cubemain.txt     mod 1..5 of the "usetype,crf" recipes
  auto_affixes  automagic.txt    mod1..3 (+ affix tiers)
  property_groups propertygroups.txt Prop1..8

Affix tiers (affix_tiers):
  perfect  an item only rolls the highest tier of an affix its level allows:
           each tier's maxlevel is capped just below the next tier's level.
           Affix rows that serve several item types are first split into one
           row per type (the original becomes unspawnable, the copies are
           appended after padding the table to a fixed row count, so the row
           numbers of existing affixes, which saved items refer to, never move).
  equal    every spawnable tier of an affix is equally likely (frequency 1)
  normal   vanilla tier odds

Existing items keep their rolls; only newly generated items are perfect.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from tables import header, blank_row_like  # noqa: E402

EXCLUDE = frozenset((
    "randclassskill", "skill-rand", "charged",
    "att-skill", "death-skill", "gethit-skill", "hit-skill", "kill-skill", "levelup-skill",
    "dmg-fire", "dmg-ltng", "dmg-mag", "dmg-cold", "dmg-pois", "dmg-throw", "dmg-norm", "dmg-elem",
))
TIERS = ("perfect", "equal", "normal")
SWITCHES = ("unique", "set", "magic_rare", "superior", "runeword", "crafted", "auto_affixes",
            "property_groups")
# padding target per affix table (data rows), as in the original
PAD = {"automagic": 100, "magicprefix": 1000, "magicsuffix": 1000}


def to_num(s):
    """JS unary plus on a cell: '' -> 0, not a number -> None."""
    s = s.strip()
    if not s:
        return 0
    try:
        return float(s)
    except ValueError:
        return None


def max_out(rows, triples):
    """Sets min = max for each (code, min, max) column triple where min < max. Returns cells changed."""
    h = header(rows)
    n = 0
    for r in rows[1:]:
        for code, lo, hi in triples:
            c, a, b = h[code], h[lo], h[hi]
            if r[c] in EXCLUDE:
                continue
            x, y = to_num(r[a]), to_num(r[b])
            if x is not None and y is not None and x < y:
                r[a] = r[b]
                n += 1
    return n


def split_affixes(rows, pad_to):
    """Affix rows that spawn on several item types -> one spawnable row per type, appended."""
    h = header(rows)
    itypes = [h[f"itype{i}"] for i in range(1, 8)]
    pad = blank_row_like(rows)
    pad[h["multiply"]] = "0"
    while len(rows) - 1 < pad_to - 1:
        rows.append(list(pad))
    first_new = len(rows)
    for i in range(1, first_new):
        r = rows[i]
        types = [r[c] for c in itypes if r[c] != ""]
        if r[h["spawnable"]] != "1" or len(types) <= 1:
            continue
        r[h["spawnable"]] = "0"
        for t in types:
            new = list(r)
            new[h["spawnable"]] = "1"
            for k, c in enumerate(itypes):
                new[c] = t if k == 0 else ""
            rows.append(new)
    return first_new


def perfect_tiers(rows, real):
    """Caps each tier's maxlevel just below the next higher tier of the same affix (same
    group, first item type and mods), so an item only rolls the best tier its level allows.
    `real` = indexes of non-padding rows. Unlike the original, only rows that can actually
    drop (spawnable, frequency > 0, a level) count as tiers, every row of a tier is capped
    (not just the last one), and a tier is never made longer than vanilla. A tier that can
    spawn on rares (rare = 1) only ends where the next rare tier starts, so a magic-only top
    tier never leaves rares without the affix (magic items may then see both)."""
    h = header(rows)
    lv, mx, sp, fr, ra = h["level"], h["maxlevel"], h["spawnable"], h["frequency"], h["rare"]
    key_cols = [h[c] for c in ("group", "itype1", "mod1code", "mod2code", "mod3code",
                               "mod1param", "mod2param", "mod3param")]
    groups = {}
    for i in real:
        r = rows[i]
        lvl = to_num(r[lv])
        if r[sp] != "1" or r[fr].strip() in ("", "0") or not r[lv].strip() or lvl is None:
            continue
        groups.setdefault(tuple(r[c] for c in key_cols), []).append((int(lvl), i, r[ra] == "1"))
    capped = 0
    for tiers in groups.values():
        for lvl, i, rare in tiers:
            nxt = [t for t, _, r in tiers if t > lvl and (r or not rare)]
            if not nxt:
                continue
            cap = min(nxt) - 1
            old = to_num(rows[i][mx])
            if not rows[i][mx].strip() or old is None or old > cap:   # never lengthen a tier
                rows[i][mx] = str(cap)
                capped += 1
    return capped


def affix_table(rows, name, tiers):
    """automagic / magicprefix / magicsuffix: max values, then the tier rule."""
    h = header(rows)
    added = 0
    real = range(1, len(rows))
    if tiers == "perfect":
        before = len(rows)
        first_new = split_affixes(rows, PAD[name])
        added = len(rows) - first_new
        real = [i for i in range(1, len(rows)) if i < before or i >= first_new]
    n = max_out(rows, [(f"mod{i}code", f"mod{i}min", f"mod{i}max") for i in (1, 2, 3)])
    line = f"{name}: {n} ranges maxed"
    if tiers == "equal":
        f = h["frequency"]
        for i in real:
            if rows[i][f] not in ("", "0"):
                rows[i][f] = "1"
        line += ", all tiers equally likely"
    elif tiers == "perfect":
        line += f", {added} per-type affix rows added, {perfect_tiers(rows, real)} lower tiers capped"
    return line


def apply(tables, opts):
    """Mutates the given tables in place. `tables`: name -> rows for every table the
    enabled switches need. `opts`: switch -> bool, plus 'affix_tiers'. Returns change lines."""
    tiers = opts.get("affix_tiers", "perfect")
    log = []
    if opts.get("unique"):
        n = max_out(tables["uniqueitems"], [(f"prop{i}", f"min{i}", f"max{i}") for i in range(1, 13)])
        log.append(f"uniqueitems: {n} ranges maxed")
    if opts.get("set"):
        n = max_out(tables["setitems"], [(f"prop{i}", f"min{i}", f"max{i}") for i in range(1, 10)]
                    + [(f"aprop{i}{x}", f"amin{i}{x}", f"amax{i}{x}") for i in range(1, 6) for x in "ab"])
        log.append(f"setitems: {n} ranges maxed")
    if opts.get("magic_rare"):
        for t in ("magicprefix", "magicsuffix"):
            log.append(affix_table(tables[t], t, tiers))
    if opts.get("auto_affixes"):
        log.append(affix_table(tables["automagic"], "automagic", tiers))
    if opts.get("superior"):
        q = tables["qualityitems"]
        h = header(q)
        for r in q[1:]:
            for i in (1, 2):
                r[h[f"mod{i}min"]] = r[h[f"mod{i}max"]]
        log.append(f"qualityitems: {len(q) - 1} superior mods at max")
    if opts.get("runeword"):
        n = max_out(tables["runes"], [(f"T1Code{i}", f"T1Min{i}", f"T1Max{i}") for i in range(1, 8)])
        log.append(f"runes: {n} runeword ranges maxed")
    if opts.get("crafted"):
        cm = tables["cubemain"]
        h = header(cm)
        crafts = [r for r in cm[1:] if r[h["output"]] == '"usetype,crf"']
        n = max_out([cm[0]] + crafts, [(f"mod {i}", f"mod {i} min", f"mod {i} max") for i in range(1, 6)])
        log.append(f"cubemain: {n} crafted ranges maxed ({len(crafts)} recipes)")
    if opts.get("property_groups"):
        n = max_out(tables["propertygroups"], [(f"Prop{i}", f"ModMin{i}", f"ModMax{i}") for i in range(1, 9)])
        log.append(f"propertygroups: {n} ranges maxed")
    return log


def needed(opts):
    """Table names the enabled switches read and write."""
    m = {"unique": ["uniqueitems"], "set": ["setitems"], "magic_rare": ["magicprefix", "magicsuffix"],
         "superior": ["qualityitems"], "runeword": ["runes"], "crafted": ["cubemain"],
         "auto_affixes": ["automagic"], "property_groups": ["propertygroups"]}
    return [t for s in SWITCHES if opts.get(s) for t in m[s]]
