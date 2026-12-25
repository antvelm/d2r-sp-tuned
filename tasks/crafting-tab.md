# Task: Crafting tab in the tuner (all Horadric Cube recipes)

Status: **done** (2026-12-25). Logic in `tuner/src/craft.rs`, screen in `tuner/src/app/craft_tab.rs`, user docs in `tuner/README.md`. The notes below are the original handover.

Chosen by the user: crafts + useful recipes, all affixes with the locked ones grey, show only, and all four extras plus a base item hint.

Settled while building (game code from D2MOO, checked with Maxroll):

- Craft level = character level x plvl% + item level x ilvl%, each rounded down on its own.
- Affix counts and the affix level formula from memory below are right. From craft level 71 always 4.
- Level to wear = highest affix `levelreq` + 10 + 3 per affix, 98 at most.
- The affix draw is over 0..=total, so the last affix in the table gets one extra weight.

Still open: whether the game allows set item upgrades offline (`firstLadderSeason` 1, `lastLadderSeason` 2). The app says so.

## What the user asked for

"Add all cube crafting recipes into the mod tuner as new tab. There are some cool crafting item recipes and I don't remember all, and I want to see all the details like item lvl, possible craft affixes, stats etc."

So: a browsable reference inside the tuner, for gamepad on a Steam Deck (1280x800) and for Windows. For each recipe: ingredients, resulting item, item level rules, fixed craft stats, and which random affixes can roll. The user liked the real game icons on the Upgrade tab and will want them here too. The user reads best in plain, simple English.

## Start here

1. Follow `CLAUDE.md`. This is a big feature, so run the `ask-suggest` skill first (questions below).
2. Read `tuner/src/upgrade.rs` and the `Tab::Upgrade`, `Row::Make`, `icon()`, `draw_stone()` parts of `tuner/src/app.rs`: same UI style, icons and stash counts can be reused.
3. This is display only. It must not change drop logic or the build output, so `build.py` and parity are not affected. If that changes, port it to both sides and run `--parity`.

## Facts checked in the 3.4.95032 tables

Source: `reference/data/global/excel/` (tab separated, latin-1, local only, git-ignored). `cubemain.txt` has 227 rows.

- **36 crafted recipes**, output `"usetype,crf"`, all enabled: 4 families x 9 slots (Helm, Boots, Gloves, Belt, Shield, Body, Amulet, Ring, Weapon).

  | Family | Gem | Fixed stats on every piece (vanilla ranges) |
  |---|---|---|
  | Hit Power | Perfect Sapphire (`gpb`) | 5% chance of level 4 Frost Nova when struck (`gethit-skill` 44; confirm the skill name), attacker takes damage |
  | Blood | Perfect Ruby (`gpr`) | life steal 1-3 (1-4 amulet, weapon), life 10-20 |
  | Caster | Perfect Amethyst (`gpv`) | mana regen 4-10, mana 10-20 |
  | Safety | Perfect Emerald (`gpg`) | damage reduced 1-4, magic damage reduced 1-2 |

  Each piece also has one or two slot stats (e.g. Caster Amulet: `cast1` 5-10; Blood Gloves: `crush` 5-10). Read `mod 1..5` from the table, don't hardcode them.
- Every craft takes 1 magic item + 1 jewel + 1 rune + 1 perfect gem. The rune differs per slot.
- `input 1` such as `"fhl,mag,upg"`: base code, quality, and `upg` = the exceptional/elite versions of that base work too (`normcode/ubercode/ultracode` in armor.txt). Rings, amulets and weapons use item types (`ring`, `amul`, `blun`, `axe`, `rod`, `spea`).
- **Item level**: `plvl` = 50 and `ilvl` = 50 for all 36, so craft ilvl = 50% of character level + 50% of the input item's ilvl (confirm the rounding).
- Other **enabled** recipes: rune and gem upgrades (already on the Upgrade tab), potions, re-roll magic (3 perfect gems, `ilvl` 100), re-roll rare (6 perfect skulls, 40/40; skull + SoJ, 66/66), add socket to rare, socket normal armor/weapon/helm/shield, repair and recharge, clear sockets, normal -> exceptional -> elite for rare, unique and set items, prismatic amulet and the magic rings, magic item recipes (Shield of Spikes, Sword of the Leech, Savage Polearm...), Token of Absolution, the Pandemonium and Colossal Summit portals, and 5 or 6 "Crafted ..." sunder charm recipes (Rotting Fissure, Cold Rupture, Crack of the Heavens, Flame Rift, Bone Break, Black Cleft).
- **Not usable**: rows with `enabled` 0 (Virulent, Gelid, Magnetic, Incendiary, Breaching, Mystical gear) and the "Tempered" rows with `enabled` empty. Hide them, or show them clearly marked as switched off in the game.
- `min diff`, `firstLadderSeason`, `lastLadderSeason`, `op`/`param`/`value` and `class` can limit a recipe. Check them before calling a recipe available.

## Affixes

- Tables: `magicprefix.txt` (722 rows), `magicsuffix.txt` (786), `automagic.txt` (44). Columns: `spawnable`, `rare`, `level`, `maxlevel`, `levelreq`, `classspecific`, `class`, `frequency`, `group`, `mod1..3 code/param/min/max`, `itype1..7` (allowed types), `etype1..5` (excluded types).
- Crafted items use rare affixes (`rare` = 1, `spawnable` = 1, `frequency` > 0). Match item types through the parents in `itemtypes.txt` (`Equiv1`, `Equiv2`).
- Only one affix per `group`. Prefixes and suffixes: at most 3 of each.
- From memory, **verify before showing**: number of random affixes by craft ilvl: 1-30: 1-4 (40/20/20/20%), 31-50: 2-4 (60/20/20%), 51-70: 3-4 (80/20%), 71+: always 4.
- From memory, **verify**: affix level from ilvl and the base's `level` (qlvl), with `magic lvl` added for bases that have it: if qlvl > ilvl then ilvl = qlvl; alvl = ilvl - qlvl/2 when ilvl < 99 - qlvl/2, otherwise 2*ilvl - 99. Rings, amulets and circlets matter most here.
- Required level of a craft is higher than its affixes: verify the formula too (highest affix levelreq + 10 + 3 per affix, from memory).

## The mod changes this, so show the modded values

- `[perfect] crafted = true` (on for this user) maxes every crafted range in `cubemain.txt` (`tuner/src/build/perfect.rs`, `tools/perfect.py`).
- `[perfect] affix_tiers` and `magic_rare` change which affix tiers can roll and their values. This user has `affix_tiers = "perfect"` and `magic_rare = false`.
- Best source: the tables of the **built mod** (`<game_dir>/mods/SPTuned/SPTuned.mpq/data/global/excel/`) when present, else `reference/`. Not every table is in the mod folder: the current build has cubemain, automagic, armor, weapons and misc, but no magicprefix/magicsuffix, so fall back per file. Say on screen which one is shown.
- `excel/base/` holds the non-Warlock version of the tables. Pick the one the user's game loads (check how `build/mod.rs` treats the two).

## Suggested design

List level: group by family (Hit Power, Blood, Caster, Safety) and then "Other useful recipes". Each row: ingredient icons, name, one-line key stats. A opens details:

- ingredients with icons and have/needed from the shared stash (`upgrade::read_stock`), plus the accepted base items including exceptional and elite
- fixed stats with real ranges (mod values, vanilla in grey if different)
- a calculator: left/right sets character level and input item level, shows craft ilvl, affix level and number of random affixes, plus the ilvl needed for the next threshold
- possible prefixes and suffixes for that item type: name, stat text, affix level, chance by `frequency`; grey out those above the current affix level

Readable stat text: turning mod codes (`cast1`, `gethit-skill`, `red-mag`...) into text needs `properties.txt` and `itemstatcost.txt`, and the game's string tables are **not** extracted (no `reference/data/local`). A small hand-written code -> text map for the codes that can appear is probably simpler than parsing strings; add a test that fails for a code without text.

Icons: jewels, rings, amulets, base items are in the game under `data/hd/global/ui/items/...` (only `misc/rune/` and `misc/gem/` are extracted now). `hd/items/items.json` maps codes to files (not checked). Never commit Blizzard art; load from `reference/` and fall back to text.

## Questions for ask-suggest

1. Scope: only the 36 crafts + useful recipes (recommended), or every enabled recipe?
2. Affix list: only those that can roll at the chosen level (recommended), or all with the locked ones greyed out?
3. View only (recommended), or also craft from the tuner? Crafting would create real items in save files: much bigger and riskier.
4. Extras: ilvl calculator, "can make now" filter from the stash, favourites, search by stat (e.g. "faster cast").

## Done when

- Every enabled recipe in scope is listed, and a test compares the count and ingredients with `cubemain.txt` (skip when `reference/` is missing, CI does not have it).
- Three crafts are checked by hand against a trusted source (Caster Amulet, Blood Gloves, Hit Power Gloves), affix list included.
- Screenshots at 1280x800 look right, everything works by gamepad, `cargo test` passes, `tuner/README.md` has the new tab.

## Building and testing on the Steam Deck

SteamOS has no compiler. A podman image `sptuned-dev` (rust:1-bookworm + libudev-dev pkg-config libxkbcommon-dev libgl1-mesa-dev xvfb libgl1-mesa-dri libsdl2-2.0-0 imagemagick xdotool and X11 libs) was made for this. If it is gone, rebuild it from those packages.

```sh
W=<a scratch folder>   # keeps target/ and the cargo cache out of the repo
podman run --rm --security-opt label=disable -v "$PWD":/repo -v "$W":/w \
  -e CARGO_HOME=/w/cargo -e CARGO_TARGET_DIR=/w/target -w /repo/tuner sptuned-dev cargo test --release
```

For screenshots: start `Xvfb :9 -screen 0 1280x800x24`, run the tuner with `DISPLAY=:9 LIBGL_ALWAYS_SOFTWARE=1 --root <copy of the repo> --fullscreen` and a test `HOME`, drive it with `xdotool key` (E = next tab), capture with `import -window root`. Never test against the real save folder.

Extracting more icons: `tools/casc_extract.py` needs CascLib. On Linux it must be given a folder with links `data` -> `<D2R>/Data` and `.build.info` (see `tuner/README.md`). Extract to a scratch folder and copy only the icons: the script also records the game version, which would hide outdated tables.

## Also open (not part of this task)

- **Push**: the Deck had no GitHub login on 2026-12-25, so commits may still be waiting there (`git status -sb`). After a push that touches `tuner/`, CI commits new binaries to `bin/`; then `git pull --ff-only` on the Deck.
- **Upgrade tab**: not yet confirmed in the real game. Ask the user whether the counts matched and an upgraded rune showed up.
- **More shared stash tabs**: the user asked for PlugY-like extra tabs. Recommended: the tuner swaps named sets of shared pages (type 0 only) while D2R is closed. The alternative is D2RLoader (closed source, up to 995 tabs). The user has not decided yet.
