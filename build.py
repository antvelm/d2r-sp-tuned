"""Build the SPTuned mod from settings.toml.

    python build.py                      # build with settings.toml
    python build.py --settings my.toml   # another settings file
    python build.py --dry-run            # show what would change, write nothing
    python build.py --check              # is the built mod still current for the installed game?

Always starts from the vanilla tables, applies the enabled parts in memory
(runes -> loot -> uniques -> bosses on treasureclassex.txt, bosses on monstats.txt, mercs on
hireling.txt, base MF on itemratio.txt, perfect rolls on the item/affix tables, item level on
weapons/armor/misc.txt, stash / cube on inventory.txt and the UI layouts + sprites) and writes both table sets the game ships: excel/ (with the
3.x expansion) and excel/base/. Files of disabled parts are removed from the
mod folder so the game falls back to vanilla for them.
"""
import argparse
import os
import sys
import tomllib

ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(ROOT, "tools"))
import basemf  # noqa: E402
import bosses  # noqa: E402
import loot  # noqa: E402
import itemlevel  # noqa: E402
import mercs  # noqa: E402
import perfect  # noqa: E402
import runes  # noqa: E402
import stash  # noqa: E402
import uniques  # noqa: E402
from tables import (read_table, write_table, write_modinfo,  # noqa: E402
                    game_version, read_version, write_version)

TABLE_SETS = ("", "base")
MANAGED = ("treasureclassex", "monstats", "hireling", "uniqueitems", "itemratio", "skills", "states",
           "setitems", "magicprefix", "magicsuffix", "automagic", "qualityitems", "runes", "cubemain",
           "propertygroups", "weapons", "armor", "misc", "inventory")
LOOT_KEYS = ("uber_keys_mult", "ancient_statue_mult", "sunder_mult", "sunder_even_types",
             "essence_mult", "jewelry_mult", "jewelry_unique_mod", "jewelry_set_mod",
             "chase_jewelry_rarity")


def loot_params(cfg):
    p = cfg.get("preset", "sp")
    if p == "custom":
        base = dict(loot.PRESETS["sp"])
        base.update({k: cfg[k] for k in LOOT_KEYS if k in cfg})
        return base
    if p in loot.PRESETS:
        return dict(loot.PRESETS[p])
    sys.exit(f"settings: unknown loot.preset '{p}' (mild | sp | generous | custom)")


def uniques_params(cfg):
    p = cfg.get("preset", "sp")
    if p == "custom":
        hours = float(cfg.get("hours_per_item", 25))
    elif p in uniques.PRESETS:
        hours = uniques.PRESETS[p]
    else:
        sys.exit(f"settings: unknown uniques.preset '{p}' (mild | sp | generous | custom)")
    items = cfg.get("items") or list(uniques.CHASE)
    items = [n for n in items if n not in set(cfg.get("exclude", []))] + list(cfg.get("extra", []))
    return dict(hours_per_item=hours, items=items)


def rune_params(cfg):
    p = cfg.get("preset", "sp")
    if p == "custom":
        q, mult = float(cfg.get("curve_q", 1.12)), int(cfg.get("rune_mult", 12))
    elif p in runes.PRESETS and runes.PRESETS[p]:
        q, mult = runes.PRESETS[p]["q"], runes.PRESETS[p]["rune_mult"]
    else:
        sys.exit(f"settings: unknown runes.preset '{p}' (mild | sp | generous | custom)")
    return dict(q=q, rune_mult=mult,
                countess_floor=bool(cfg.get("countess_vanilla_floor", True)),
                countess_bonus_picks=int(cfg.get("countess_bonus_rolls", 1)))


def perfect_params(cfg):
    tiers = str(cfg.get("affix_tiers", "perfect")).lower()
    if tiers not in perfect.TIERS:
        sys.exit(f"settings: perfect.affix_tiers must be perfect | equal | normal, not {tiers!r}")
    p = {k: bool(cfg.get(k, True)) for k in perfect.SWITCHES}
    p["affix_tiers"] = tiers
    return p


def item_level_params(cfg):
    return {k: bool(cfg.get(k, True)) for k in itemlevel.SWITCHES}


def stash_params(cfg):
    tabs = str(cfg.get("advanced_tabs", "merge")).lower()
    if tabs not in stash.TAB_MODES:
        sys.exit(f"settings: stash.advanced_tabs must be keep | merge, not {tabs!r}")
    return tabs


def extracted_version(excel):
    """Game version recorded by casc_extract.py in the extraction root (reference/)."""
    d = os.path.abspath(excel)
    for _ in range(5):
        v = read_version(d)
        if v:
            return v
        d = os.path.dirname(d)
    return None


def version_status(game, tables, label):
    """Line describing how `tables` (version the data came from) compares to `game`."""
    if not game:
        return False, f"installed game version unknown (no .build.info in game_dir); can't check the {label}"
    if not tables:
        return False, (f"{label}: game version not recorded. Re-extract with tools/casc_extract.py "
                       "(it now records the version), then rebuild.")
    if tables != game:
        return False, (f"{label} come from game {tables}, but the installed game is {game}. "
                       "Re-extract with tools/casc_extract.py, then run python build.py, or the mod's "
                       "old tables hide new items, monsters and fixes from the patch.")
    return True, f"{label} match the installed game ({game})"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--settings", default=os.path.join(ROOT, "settings.toml"))
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--no-check", action="store_true", help="skip the rune vanilla-floor check")
    ap.add_argument("--check", action="store_true",
                    help="only report whether the built mod and extracted tables match the installed game")
    a = ap.parse_args()
    with open(a.settings, "rb") as f:
        s = tomllib.load(f)

    excel = os.path.join(ROOT, s.get("vanilla_excel", "reference/data/global/excel"))
    if not os.path.exists(os.path.join(excel, "treasureclassex.txt")):
        sys.exit(f"no vanilla tables in {excel}; extract them first (see README)")
    name = s.get("mod_name", "SPTuned")
    mpq = os.path.join(s["game_dir"], "mods", name, f"{name}.mpq")
    mod_dir = os.path.dirname(mpq)
    game_v, ref_v = game_version(s["game_dir"]), extracted_version(excel)
    if a.check:
        ok_ref, line_ref = version_status(game_v, ref_v, "extracted tables")
        ok_mod, line_mod = version_status(game_v, read_version(mod_dir), "built mod tables")
        if not os.path.isdir(mod_dir):
            ok_mod, line_mod = False, f"no mod built yet in {mod_dir}"
        print(("OK   " if ok_ref else "OLD  ") + line_ref)
        print(("OK   " if ok_mod else "OLD  ") + line_mod)
        sys.exit(0 if ok_ref and ok_mod else 1)
    ok_ref, line_ref = version_status(game_v, ref_v, "extracted tables")
    if ok_ref:
        print(line_ref)
    else:
        bar = "!" * 78
        for line in (bar, "WARNING: " + line_ref, bar):
            print(line)
    R, L, U, B, M, F, P, I, S, C = (s.get(k, {}) for k in ("runes", "loot", "uniques", "bosses", "mercs", "base_mf",
                                                          "perfect", "item_level", "stash", "cube"))
    on = {k: bool(v.get("enabled", False)) for k, v in
          (("runes", R), ("loot", L), ("uniques", U), ("bosses", B), ("mercs", M), ("base_mf", F),
           ("perfect", P), ("item_level", I), ("stash", S), ("cube", C))}
    mf = int(F.get("magic_find", 100))
    mf_mode = str(F.get("mode", "additive")).lower()
    if mf_mode not in ("additive", "table"):
        sys.exit(f'base_mf mode must be "additive" or "table", not {mf_mode!r}')
    if on["base_mf"] and mf <= 0:
        on["base_mf"] = False
    print("parts:", ", ".join(f"{k} {'ON' if v else 'off'}" for k, v in on.items()))
    if on["runes"]:
        rp = rune_params(R)
        print(f"  runes: preset {R.get('preset', 'sp')} (q={rp['q']}, rune_mult={rp['rune_mult']}, "
              f"countess floor {'on' if rp['countess_floor'] else 'off'})")
    if on["loot"]:
        lp = loot_params(L)
        print(f"  loot: preset {L.get('preset', 'sp')} (" + ", ".join(f"{k}={v}" for k, v in lp.items()) + ")")
    if on["uniques"]:
        up = uniques_params(U)
        print(f"  uniques: preset {U.get('preset', 'sp')} (~1 per {up['hours_per_item']:g} h each, "
              f"{len(up['items'])} uniques)")
    if on["perfect"]:
        pp = perfect_params(P)
        print(f"  perfect: affix tiers {pp['affix_tiers']}, "
              + ", ".join(k for k in perfect.SWITCHES if pp[k]))
    if on["item_level"]:
        ip = item_level_params(I)
        print("  item level: " + ", ".join(k for k in itemlevel.SWITCHES if ip[k]))
    tabs = stash_params(S)
    if on["stash"]:
        print(f"  stash: {stash.STASH_GRID[0]}x{stash.STASH_GRID[1]} tabs, advanced tabs {tabs}")
    if on["cube"]:
        print(f"  cube: {stash.CUBE_GRID_X}x4")
    if (on["stash"] or on["cube"]) and s.get("savepath", "../") == "../":
        print("  WARNING: stash/cube use your normal saves (savepath \"../\"). Items in the extra space can be lost "
              "if those characters are opened without this part (vanilla game, or the part switched off). "
              "Empty the extra space first, or use savepath \"SPTuned/\".")

    for sub in TABLE_SETS:
        src = os.path.join(excel, sub)
        if not os.path.exists(os.path.join(src, "treasureclassex.txt")):
            continue
        out = {}
        tc_v = read_table(os.path.join(src, "treasureclassex.txt"))
        tc = tc_v
        if on["runes"]:
            tc = runes.apply(tc_v, **rp)
        if on["loot"]:
            tc = [list(r) for r in tc]
            un = read_table(os.path.join(src, "uniqueitems.txt"))
            log = loot.apply(tc, un, lp)
            reduced = [line for line in log if "reduced" in line and "Pandemonium Key" not in line]
            print(f"  excel/{sub}: loot -> {len(log)} table changes"
                  + (f" ({len(reduced)} tables without NoDrop lose a little of their other drops)" if reduced else ""))
            if lp.get("chase_jewelry_rarity"):
                out["uniqueitems"] = un
        if on["uniques"]:
            tc = [list(r) for r in tc]
            un_u = read_table(os.path.join(src, "uniqueitems.txt"))
            ms_u = read_table(os.path.join(src, "monstats.txt"))
            for line in uniques.apply(tc, un_u, up, ms_u, uniques.superunique_levels(src)):
                print(f"  excel/{sub}: uniques {line}")
        if (on["runes"] or on["loot"] or on["uniques"]) and not a.no_check:
            fails = runes.floor_check(tc_v, tc)
            print(f"  excel/{sub}: rune floor check "
                  + ("OK (no rune rarer than vanilla)" if not fails else f"{len(fails)} runes rarer than vanilla"))
        if on["bosses"]:
            tc = [list(r) for r in tc]
            ms = read_table(os.path.join(src, "monstats.txt"))
            log = bosses.apply(ms, tc, keep_statues=bool(B.get("keep_ancient_statues", True)))
            print(f"  excel/{sub}: bosses -> {len(log)} boss/difficulty entries now use quest drops")
            out["monstats"] = ms
        if on["runes"] or on["loot"] or on["uniques"] or on["bosses"]:
            out["treasureclassex"] = tc
        if on["mercs"]:
            hl = read_table(os.path.join(src, "hireling.txt"))
            for line in mercs.apply(hl, float(M.get("revive_cost_fraction", 0.2))):
                print(f"  excel/{sub}: mercs {line}")
            out["hireling"] = hl

        if on["base_mf"] and mf_mode == "additive":
            sk = read_table(os.path.join(src, "skills.txt"))
            stt = read_table(os.path.join(src, "states.txt"))
            print(f"  excel/{sub}: base MF {mf}% (additive) -> " + "; ".join(basemf.apply_additive(sk, stt, mf)))
            out["skills"], out["states"] = sk, stt
        elif on["base_mf"]:
            ir = read_table(os.path.join(src, "itemratio.txt"))
            print(f"  excel/{sub}: base MF {mf}% (table) -> " + "; ".join(basemf.apply(ir, mf)))
            out["itemratio"] = ir

        if on["perfect"]:
            pt = {t: out.get(t) or read_table(os.path.join(src, f"{t}.txt")) for t in perfect.needed(pp)}
            for line in perfect.apply(pt, pp):
                print(f"  excel/{sub}: perfect {line}")
            out.update(pt)
        if on["item_level"]:
            it = {t: read_table(os.path.join(src, f"{t}.txt")) for t in itemlevel.needed(ip)}
            for line in itemlevel.apply(it, ip):
                print(f"  excel/{sub}: item level {line}")
            out.update(it)
        if on["stash"] or on["cube"]:
            inv = read_table(os.path.join(src, "inventory.txt"))
            log = stash.apply_inventory(inv, on["stash"], on["cube"])
            print(f"  excel/{sub}: stash/cube -> {len(log)} grids bigger")
            out["inventory"] = inv

        if a.dry_run:
            continue
        dest = os.path.join(mpq, "data", "global", "excel", sub)
        for t in MANAGED:
            path = os.path.join(dest, f"{t}.txt")
            if t in out:
                write_table(out[t], path)
            else:
                for ext in (".txt", ".bin"):  # disabled part: fall back to vanilla
                    stale = os.path.join(dest, t + ext)
                    if os.path.exists(stale):
                        os.remove(stale)
                        print(f"  removed {stale}")

    data_root = os.path.dirname(os.path.dirname(os.path.abspath(excel)))   # reference/data
    ui = {}
    if on["stash"] or on["cube"]:
        for k, v in stash.layouts(data_root, on["stash"], tabs, on["cube"]).items():
            ui["global/ui/layouts/" + k] = v
        for k, v in stash.sprites(data_root, on["stash"], tabs, on["cube"]).items():
            ui["hd/" + k] = v
        print(f"  ui: {sum(k.endswith('.json') for k in ui)} layouts, {sum(k.endswith('.sprite') for k in ui)} sprites")
    if a.dry_run:
        print("dry run: nothing written")
        return
    managed_ui = (["global/ui/layouts/" + k for k in stash.managed_layouts()]
                  + ["hd/" + k for k in stash.managed_sprites()])
    for k in managed_ui:
        path = os.path.join(mpq, "data", *k.split("/"))
        if k in ui:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(ui[k])
        elif os.path.exists(path):
            os.remove(path)
            print(f"  removed {path}")
    write_modinfo(mpq, name, s.get("savepath", "../"))
    # D2R 3.x compares a mod's data/global/dataversionbuild.txt with the game's and
    # warns "Data version mismatch ... Detected data version: unknown" without it.
    dvb = os.path.join(ROOT, "reference", "data", "global", "dataversionbuild.txt")
    if os.path.exists(dvb):
        dest = os.path.join(mpq, "data", "global", "dataversionbuild.txt")
        os.makedirs(os.path.dirname(dest), exist_ok=True)   # missing when every part is off
        with open(dvb, "rb") as fi, open(dest, "wb") as fo:
            fo.write(fi.read())
    else:
        print("WARNING: reference/data/global/dataversionbuild.txt missing; the game will show a "
              "data version warning. Extract it with --filter dataversionbuild.")
    if ref_v:
        write_version(mod_dir, ref_v)    # lets `python build.py --check` spot a later game patch
    print(f"mod written to {os.path.dirname(mpq)}")
    print(f"launch with: -mod {name} -txt")


if __name__ == "__main__":
    main()
