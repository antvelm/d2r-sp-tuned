"""Render docs/perfect-rolls.html (standalone) + docs/perfect-index.html (artifact
version) from docs/perfect-template.html, with the Perfect rolls and Item level
numbers computed from the vanilla tables in reference/.

    python tools/make_perfect_page.py
"""
import html
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import itemlevel  # noqa: E402
import perfect  # noqa: E402
from site_nav import nav, standalone  # noqa: E402
from tables import read_table, header  # noqa: E402

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
V = os.path.join(ROOT, "reference", "data", "global", "excel")
ALVL = 85
SWITCH_TEXT = [
    ("unique", "uniqueitems.txt", "Unique item properties (up to 12 per item)"),
    ("set", "setitems.txt", "Set item properties and their partial-set bonuses"),
    ("magic_rare", "magicprefix.txt, magicsuffix.txt", "Magic and rare affixes, plus the affix tier rule below"),
    ("superior", "qualityitems.txt", "Superior (high quality) bonuses: enhanced damage/defense, durability, attack rating"),
    ("runeword", "runes.txt", "Runeword properties (Enigma, Infinity, Grief...)"),
    ("crafted", "cubemain.txt", "Horadric Cube crafted items: the fixed mods of each craft recipe"),
    ("auto_affixes", "automagic.txt", "Automatic affixes: class items' and some bases' built-in mods, plus the tier rule"),
    ("property_groups", "propertygroups.txt", "Random property groups that some items pick a property from"),
]
IL_TEXT = [("weapons", "Every weapon except throwing potions", ("weapons",)),
           ("armor", "Every armor: helms, body armor, shields, gloves, belts, boots", ("armor",)),
           ("jewelry", "Rings and amulets", ("amu", "rin")),
           ("charms", "Small, large and grand charms", ("cm1", "cm2", "cm3")),
           ("jewels", "Jewels", ("jew",))]


def load(names):
    return {n: read_table(os.path.join(V, f"{n}.txt")) for n in names}


def num(s):
    v = perfect.to_num(s)
    return int(v) if v is not None else None


def droppable(r, h):
    return r[h["spawnable"]] == "1" and r[h["frequency"]].strip() not in ("", "0") and r[h["level"]].strip()


def ladder(table, group, code, itype):
    """Vanilla rows of one affix ladder on one item type, with their perfect-mode counterparts."""
    van = load([table])[table]
    mod = [list(r) for r in van]
    perfect.affix_table(mod, table, "perfect")
    h = header(van)
    its = [h[f"itype{i}"] for i in range(1, 8)]
    pick = lambda r: r[h["group"]] == group and r[h["mod1code"]] == code
    out = []
    for r in van[1:]:
        if not (pick(r) and droppable(r, h) and itype in [r[c] for c in its]):
            continue
        p = next(m for m in mod[1:] if pick(m) and droppable(m, h) and m[h["itype1"]] == itype
                 and m[h["Name"]] == r[h["Name"]] and m[h["level"]] == r[h["level"]])
        out.append(dict(name=r[h["Name"]], lvl=num(r[h["level"]]), max=r[h["maxlevel"]].strip(),
                        lo=num(r[h["mod1min"]]), hi=num(r[h["mod1max"]]), freq=num(r[h["frequency"]]),
                        rare=r[h["rare"]] == "1", plvl=num(p[h["level"]]), pmax=p[h["maxlevel"]].strip(),
                        val=num(p[h["mod1max"]])))
    return out


def lv(lo, hi):
    return f"{lo}+" if not hi else f"{lo}-{hi}"


def rows_html(lad, weight=True):
    out = []
    for t in lad:
        cells = [f'<td class="name">{html.escape(t["name"])}</td>',
                 f'<td class="num van">{lv(t["lvl"], t["max"])}</td>',
                 f'<td class="num van">{t["lo"]}-{t["hi"]}</td>']
        if weight:
            cells.append(f'<td class="num">{t["freq"]}</td>')
        cells += [f'<td>{"yes" if t["rare"] else ""}</td>',
                  f'<td class="num mod">{lv(t["plvl"], t["pmax"])}</td>',
                  f'<td class="num mod">{t["val"]}</td>']
        out.append("<tr>" + "".join(cells) + "</tr>")
    return "\n".join(out)


def top_chance(lad, rare, mode):
    """Chance an affix from this ladder is the top-value tier at affix level ALVL."""
    def ok(lo, hi):
        return lo <= ALVL and (not hi or int(hi) >= ALVL)
    top = max(t["hi"] for t in lad)
    cand = [t for t in lad if (t["rare"] or not rare)]
    if mode == "perfect":
        el = [(t, t["freq"]) for t in cand if ok(t["plvl"], t["pmax"])]
    else:
        el = [(t, t["freq"] if mode == "normal" else 1) for t in cand if ok(t["lvl"], t["max"])]
    tot = sum(w for _, w in el)
    return sum(w for t, w in el if t["hi"] == top) / tot if tot else None


def pct(x):
    return "none" if x is None else f"{x:.0%}" if x >= 0.1 or x == 0 else f"{x:.1%}"


def unique_example():
    un = load(["uniqueitems"])["uniqueitems"]
    h = header(un)
    r = next(r for r in un if r[0] == "Arreat's Face")
    props = {r[h[f"prop{i}"]]: (r[h[f"min{i}"]], r[h[f"max{i}"]]) for i in range(1, 13)}
    (a, b), (c, d) = props["ac%"], props["lifesteal"]
    return (f"Arreat's Face always has {b}% enhanced defense (vanilla {a}-{b}) "
            f"and {d}% life steal ({c}-{d})")


def main():
    opts = {k: True for k in perfect.SWITCHES}
    opts["affix_tiers"] = "perfect"
    log = perfect.apply(load(perfect.needed(opts)), opts)
    facts = []
    for line in log:
        table, rest = line.split(": ", 1)
        n, what = rest.split(" ", 1)
        facts.append(f'<div class="fact"><b>{n}</b><span><code>{table}.txt</code> · {html.escape(what)}</span></div>')
    switches = "\n".join(f'<tr><td><code>{k}</code></td><td><code>{t}</code></td><td>{w}</td></tr>'
                         for k, t, w in SWITCH_TEXT)

    ac = ladder("magicprefix", "101", "ac%", "armo")
    odds = "\n".join(
        f'<tr><td>{label}: chance it is the top tier ({max(t["hi"] for t in ac)}%)</td>'
        + "".join(f'<td class="num{" mod" if m == "perfect" else ""}">{pct(top_chance(ac, rare, m))}</td>'
                  for m in ("normal", "equal", "perfect")) + "</tr>"
        for label, rare in (("Magic", False), ("Rare", True)))
    life = ladder("magicsuffix", "26", "hp", "tors")

    il = itemlevel.apply(load(itemlevel.needed({k: True for k in itemlevel.SWITCHES})),
                         {k: True for k in itemlevel.SWITCHES})
    counts = {ln.split(":")[0]: int(ln.split(": ")[1].split()[0]) for ln in il}
    misc = load(["misc"])["misc"]
    mh = header(misc)
    il_rows = []
    for k, text, codes in IL_TEXT:
        n = counts[k] if k in ("weapons", "armor") else sum(1 for r in misc[1:] if r[mh["code"]] in codes)
        il_rows.append(f'<tr><td><code>{k}</code></td><td>{text}</td><td class="num">{n}</td></tr>')

    tpl = open(os.path.join(ROOT, "docs", "perfect-template.html"), encoding="utf-8").read()
    out = (tpl.replace("__NAV__", nav("perfect")).replace("__UEX__", unique_example())
              .replace("__FACTS__", "\n".join(facts)).replace("__SWITCHES__", switches)
              .replace("__AC_ROWS__", rows_html(ac)).replace("__AC_ODDS__", odds)
              .replace("__LIFE_ROWS__", rows_html(life, weight=False))
              .replace("__IL_ROWS__", "\n".join(il_rows)))
    open(os.path.join(ROOT, "docs", "perfect-index.html"), "w", encoding="utf-8").write(out)
    open(os.path.join(ROOT, "docs", "perfect-rolls.html"), "w", encoding="utf-8").write(standalone(out))
    print("\n".join(log + il))
    print("wrote docs/perfect-rolls.html and docs/perfect-index.html")


if __name__ == "__main__":
    main()
