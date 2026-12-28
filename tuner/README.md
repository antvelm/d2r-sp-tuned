# SPTuned Tuner

A controller-friendly settings app for SPTuned. It edits `settings.toml` (comments and layout are kept), switches presets, saves your own profiles and builds the mod, all with a gamepad, keyboard, mouse or touch. **No Python needed**: the build is built into the app (a Rust port of `build.py` that writes byte-for-byte the same files).

- **Steam Deck**: native Linux app, fullscreen in Game Mode, driven by the Deck's controls.
- **Windows**: `sptuned-tuner.exe`, windowed (F11 or Setup → Fullscreen toggles), or start it with `--fullscreen`.

Ready-built in the repo: [`bin/sptuned-tuner`](../bin/) (Linux / Steam Deck) and [`bin/sptuned-tuner.exe`](../bin/) (Windows). CI rebuilds both on every push to `main` that changes `tuner/`, commits them to `bin/` and also puts them on the [tuner-latest release](https://github.com/antvelm/d2r-sp-tuned/releases/tag/tuner-latest).

## What it does

| Tab | |
|---|---|
| Overview | Every part on/off and its preset at a glance, plus warnings (game folder missing, vanilla tables missing, mod older than the game, bigger stash/cube on shared saves). |
| Runes / Loot / Uniques / Items (perfect rolls, item level, stash, cube) / Bosses · Mercs · MF | Every setting. Changing a "custom only" value switches that part to `custom`, starting from the preset's numbers. |
| Upgrade | Turn lower runes and gems from the shared stash into the one you want, without the cube, or downgrade a rune one step. See [Rune upgrades](#rune-upgrades). |
| Crafting | Look up Horadric Cube recipes: ingredients, item level, fixed stats and every random stat a craft can get, with its chance. See [Crafting](#crafting). |
| Uniques | Toggle each of the 63 chase uniques in or out (writes `uniques.exclude`). |
| Presets | One press sets the whole mod: SP (recommended), Mild, Generous, QoL only, Mod off. Save your current setup as a named profile (`profiles/<name>.toml`), load or delete it later. Profiles hold the parts only, not the game folder, so they work on PC and Deck alike. |
| Build | Save & build, dry run, version check, open mod folder, save only, revert, undo last save. Shows the build output. |
| Setup | Game folder (Detect finds D2R in ~/Documents, ~/Games, Proton prefixes and on SD cards), mod name, save folder. |

Every save keeps the previous `settings.toml` in `.tuner-backups/` (last 5). At start it checks the game version and warns if a game patch made the mod stale.

## Rune upgrades

The Upgrade tab works on the stacked runes and gems in the shared stash. Pick a rune: the row shows everything it costs, including the steps in between (Lum from Io from Hel...) and gems combined 3 to 1 when a better one is needed. Left/right sets how many, A twice makes it. The costs are the vanilla Horadric Cube recipes.

The list at the bottom of the tab goes the other way: 1 rune becomes 1 of the next lower rune (1 Zod gives 1 Cham), one at a time, A twice to do it. You lose the difference, and no gem comes back. El and gems can't be downgraded.

- **Close D2R first**, on every machine if your saves sync between them. The tuner refuses while the game runs on the same machine.
- Only the shared stash page with the stacked runes and gems is changed. Runes in normal tabs and on characters are not used.
- Every upgrade or downgrade first copies the stash to `.tuner-backups/stash/` (last 20). To go back, close D2R and copy the file you want over the one in the save folder, without the number in its name.
- A stash file the tuner can't read and write back byte for byte is left alone.

The icons are the game's own and are not in this repo. Extract them once from your install (without them the tab shows names):

```sh
python tools/casc_extract.py --game "<D2R folder>" --dll <CascLib> --filter "ui/items/misc/" --filter "ui/items/armor/" --filter "ui/items/weapon/" --filter "hd/items/items.json" --out reference
```

The Upgrade tab only needs `ui/items/misc/rune/` and `ui/items/misc/gem/`; the rest (about 100 MB) is for the Crafting tab.

This also records the current game version, so after a game patch re-extract the tables too (main README). On Linux, CascLib looks for a lowercase `data` folder: if it fails with error 2, point `--game` at a folder with links `data` -> `<D2R>/Data` and `.build.info` -> `<D2R>/.build.info`.

The stash file is read and written with the [d2s](https://crates.io/crates/d2s) crate (MIT, [license](licenses/d2s.txt)).

## Crafting

A list to look things up. It never changes a save file: you do the crafting in the cube, in the game.

**What is in it:** the 36 crafts (Hit Power, Blood, Caster, Safety), re-rolling magic and rare items, sockets, upgrading unique, rare and set items to a better base, repair, recipes for a certain item (Prismatic Amulet, resist rings...), sunder charms, Token of Absolution and the portals. Left out: runes and gems (Upgrade tab), potions, arrows and bolts, throwing axe and javelin, quest items, and recipes that are switched off in the game.

- **Find by stat**: pick a stat and see only the crafts that can have it, with the best size and the chance.
- **Only what I have runes and gems for**: reads the stacked runes, gems and materials in the shared stash. It can't check the magic item, the jewel or a potion.
- **Favourites**: X puts a recipe at the top of the list, X again takes it off.
- **A opens a recipe.** Set your character level and the level of the item you put in. The page shows the craft level, how many random stats you get, the base items with their defense and needs, and all random prefixes and suffixes. Grey ones need a higher craft level, which is shown. A on a stat shows all its sizes.

The numbers come from the built mod where it has the table, else from `reference/`; the line at the bottom of the page says which. If the mod changes a fixed stat, the normal game's value is next to it. The rules for item level, number of stats and chances follow the game code as rebuilt by [D2MOO](https://github.com/ThePhrozenKeep/D2MOO) (Diablo II 1.10 to 1.14) and [Maxroll's crafting page](https://maxroll.gg/d2/items/crafted-items). The chances are simulated, so they can be off by about half a percent.

Upgrading set items was added for Ladder seasons, and the tables don't say if it works offline: try it with a cheap item first.

## Controls

| | Gamepad | Keyboard |
|---|---|---|
| Move | D-pad / left stick | Arrows / W S |
| Change value | D-pad left/right | Arrows / A D |
| Big step | hold D-pad left/right | Shift + Arrows |
| Toggle, select, edit text | A | Enter / Space |
| Back to Overview (Crafting: back to the list), cancel edit | B | Esc |
| Reset to default | Y | R |
| Delete profile, favourite a recipe | X | Delete / X |
| Switch tab | LT / RT (or LB / RB), or Up from the top row then left/right | Q / E, Tab |
| Save & build | Start | F5 |
| Fullscreen | | F11 |

Text fields (game folder, profile name, extra uniques): press A, type, A to confirm. On the Deck, Steam + X opens the on-screen keyboard.

## Steam Deck setup

1. Switch to Desktop Mode and open Konsole.
2. Get the repo (the tuner comes with it, in `bin/`):
   ```sh
   git clone https://github.com/antvelm/d2r-sp-tuned.git ~/d2r-sp-tuned
   ```
   Later updates: `cd ~/d2r-sp-tuned && git pull`.
3. Vanilla tables: copy the `reference/` folder from your PC into `~/d2r-sp-tuned/` (same game version), or extract them on the Deck as described in the main README.
4. Steam → Games → **Add a Non-Steam Game to My Library** → Browse → `~/d2r-sp-tuned/bin/sptuned-tuner`. Optionally rename it to "SPTuned Tuner".
5. Back in Game Mode, start it. Go to **Setup → Detect game folder** once, then press Start to build.

The tuner finds the repo by looking in its own folder and the folders above it, so leave it in `bin/` (or start it with `--root /path/to/d2r-sp-tuned`).

**Controller on the Deck.** The tuner reads controllers through SDL2 (SteamOS ships it), the API Steam Input is made for, and also reads the Deck's own controller directly, so it works whatever layout Steam applies. For the cleanest setup, give it the Gamepad layout: while it runs, press the STEAM button → Controller settings → Current layout → Templates → Gamepad → Apply. Setup → Info shows which controllers the app sees and the last button pressed; `bin/sptuned-tuner --pad-test` prints the same from a terminal.

## Command line

```
sptuned-tuner [--root <repo folder>] [--fullscreen | --windowed]     # the app
sptuned-tuner --build | --dry-run | --check [--settings <file>]      # no window
sptuned-tuner --parity [--python <python>]                           # dev check, needs Python
sptuned-tuner --pad-test [seconds]                                   # which controllers it sees
```

Fullscreen is the default under gamescope (Game Mode), windowed elsewhere. `--build` builds from `settings.toml` without opening a window (for scripts or SSH); `--check` exits 1 when a game patch made the mod stale.

## Same output as build.py

`tuner/src/build/` is a port of `build.py` and `tools/` (runes, loot, uniques, bosses, mercs, base MF). `build.py` stays the reference: the docs pages and analysis tools use it. `sptuned-tuner --parity` builds the mod both ways for 8 settings variants (current settings, every preset, all-custom values, table-mode MF, Mod off) and compares every output file byte for byte. Run it after any change to the drop logic, on either side.

## Building

```sh
cd tuner
cargo build --release     # target/release/sptuned-tuner(.exe)
cargo test
```

Linux needs `libudev-dev` and `pkg-config` (gamepad support). SteamOS has no compiler: build in the podman image from `tools/dev/Containerfile` ([INSTALL.md](../INSTALL.md), step 8), or use the release from CI (`.github/workflows/tuner.yml`).
