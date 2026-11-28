# SPTuned Tuner

A controller-friendly settings app for SPTuned. It edits `settings.toml` (comments and layout are kept), switches presets, saves your own profiles and runs `build.py`, all with a gamepad, keyboard, mouse or touch.

- **Steam Deck**: native Linux app, fullscreen in Game Mode, driven by the Deck's controls.
- **Windows**: `sptuned-tuner.exe`, windowed (F11 or Setup → Fullscreen toggles), or start it with `--fullscreen`.

Ready-built in the repo: [`bin/sptuned-tuner`](../bin/) (Linux / Steam Deck) and [`bin/sptuned-tuner.exe`](../bin/) (Windows). CI rebuilds both on every push to `main` that changes `tuner/`, commits them to `bin/` and also puts them on the [tuner-latest release](https://github.com/antvelm/d2r-sp-tuned/releases/tag/tuner-latest).

## What it does

| Tab | |
|---|---|
| Overview | Every part on/off and its preset at a glance, plus warnings (game folder missing, vanilla tables missing, mod older than the game). |
| Runes / Loot / Uniques / Bosses · Mercs · MF | Every setting. Changing a "custom only" value switches that part to `custom`, starting from the preset's numbers. |
| Uniques | Toggle each of the 63 chase uniques in or out (writes `uniques.exclude`). |
| Presets | One press sets the whole mod: SP (recommended), Mild, Generous, QoL only, Mod off. Save your current setup as a named profile (`profiles/<name>.toml`), load or delete it later. Profiles hold the parts only, not the game folder, so they work on PC and Deck alike. |
| Build | Save & build, dry run, version check, save only, revert, undo last save. Shows the build output. |
| Setup | Game folder (Detect finds D2R in Proton prefixes and on SD cards), mod name, save folder. |

Every save keeps the previous `settings.toml` in `.tuner-backups/` (last 5). At start it runs `build.py --check` and warns if a game patch made the mod stale.

## Controls

| | Gamepad | Keyboard |
|---|---|---|
| Move | D-pad / left stick | Arrows / W S |
| Change value | D-pad left/right | Arrows / A D |
| Big step | LT / RT | Shift + Arrows |
| Toggle, select, edit text | A | Enter / Space |
| Back to Overview, cancel edit | B | Esc |
| Reset to default | Y | R |
| Delete profile | X | Delete / X |
| Switch tab | LB / RB | Q / E, Tab |
| Save & build | Start | F5 |
| Fullscreen | | F11 |

Text fields (game folder, profile name, extra uniques): press A, type, A to confirm. On the Deck, Steam + X opens the on-screen keyboard.

## Steam Deck setup

Needs Python 3.11+ (SteamOS ships `python3`; check with `python3 --version` in Konsole).

1. Switch to Desktop Mode and open Konsole.
2. Get the repo (the tuner comes with it, in `bin/`):
   ```sh
   git clone https://github.com/antvelm/d2r-sp-tuned.git ~/d2r-sp-tuned
   ```
   Later updates: `cd ~/d2r-sp-tuned && git pull`.
3. Vanilla tables: copy the `reference/` folder from your PC into `~/d2r-sp-tuned/` (same game version), or extract them on the Deck as described in the main README.
4. Steam → Games → **Add a Non-Steam Game to My Library** → Browse → `~/d2r-sp-tuned/bin/sptuned-tuner`. Optionally rename it to "SPTuned Tuner".
5. Back in Game Mode, start it. Go to **Setup → Detect game folder** once, then press Start to build.

The tuner finds the repo by looking in its own folder and the folders above it, so leave it in `bin/` (or start it with `--root /path/to/d2r-sp-tuned`). If Steam's controller layout for it isn't a gamepad layout, pick the "Gamepad" template in its controller settings.

## Command line

```
sptuned-tuner [--root <repo folder>] [--python <python>] [--fullscreen | --windowed]
```

Fullscreen is the default under gamescope (Game Mode), windowed elsewhere.

## Building

```sh
cd tuner
cargo build --release     # target/release/sptuned-tuner(.exe)
cargo test
```

Linux needs `libudev-dev` and `pkg-config` (gamepad support). SteamOS has no compiler: build inside a distrobox, or use the release from CI (`.github/workflows/tuner.yml`).
