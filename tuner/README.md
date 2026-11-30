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
| Uniques | Toggle each of the 63 chase uniques in or out (writes `uniques.exclude`). |
| Presets | One press sets the whole mod: SP (recommended), Mild, Generous, QoL only, Mod off. Save your current setup as a named profile (`profiles/<name>.toml`), load or delete it later. Profiles hold the parts only, not the game folder, so they work on PC and Deck alike. |
| Build | Save & build, dry run, version check, open mod folder, save only, revert, undo last save. Shows the build output. |
| Setup | Game folder (Detect finds D2R in ~/Documents, ~/Games, Proton prefixes and on SD cards), mod name, save folder. |

Every save keeps the previous `settings.toml` in `.tuner-backups/` (last 5). At start it checks the game version and warns if a game patch made the mod stale.

## Controls

| | Gamepad | Keyboard |
|---|---|---|
| Move | D-pad / left stick | Arrows / W S |
| Change value | D-pad left/right | Arrows / A D |
| Big step | hold D-pad left/right | Shift + Arrows |
| Toggle, select, edit text | A | Enter / Space |
| Back to Overview, cancel edit | B | Esc |
| Reset to default | Y | R |
| Delete profile | X | Delete / X |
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

Linux needs `libudev-dev` and `pkg-config` (gamepad support). SteamOS has no compiler: build inside a distrobox, or use the release from CI (`.github/workflows/tuner.yml`).
