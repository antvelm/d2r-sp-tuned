# Install guide for agents (new machine)

For a Claude (or other) agent that sets up SPTuned on another PC, Steam Machine or Steam Deck. Follow the steps in order, run each check, and stop and tell the user when one fails.

The Linux steps were run from a fresh clone on SteamOS 3.9 on 2026-12-26 with game version 3.4.95032. The Windows steps come from the main README and were not run again.

**You end up with:** the repo, the game's tables and icons in `reference/`, the mod built into the game folder, and the tuner app in Steam. Compiling the tuner yourself (step 8) is only needed to change it: ready builds are in `bin/`.

## Rules

- **Never open, change or test on the real save folder.** Setting up doesn't need it.
- Close D2R and Battle.net before building the mod or changing launch options.
- Synced saves: don't start D2R on this machine until steps 5 and 6 are done, even if an older build of the mod is there. Starting without the bigger stash and cube can lose items.
- Files in `reference/` and the built mod belong to Blizzard: they stay local and are git-ignored. Never commit or upload them.
- Game files are only read. The build writes only to `<game_dir>/mods/<mod_name>`.
- Setting up a machine needs no commit or push. `settings.toml` will show as changed because `game_dir` differs on each machine: don't commit that.
- SteamOS: don't unlock the system (`steamos-readonly disable`) and don't use `pacman`. Everything below works without it.

## Ask the user first (one time, all together)

1. **Which settings?** The ones in the repo, or a copy of `settings.toml` (and `profiles/`) from their other machine? Changes made in the tuner are saved on that machine only.
2. **Are the saves synced between machines** (Syncthing, cloud)? Then `[stash]`, `[cube]` and `savepath` must be the same on every machine. Items in the extra stash or cube space can be lost if a machine without the bigger stash opens those saves. See [Stash / cube and your saves](README.md#stash--cube-and-your-saves).

## 1. Check the tools

Linux: `git --version; python3 --version; podman --version`. Needs Python 3.11 or newer. SteamOS has all three.
Windows: `git --version` and `python --version`. CMake and the C++ build tools come in step 3.

D2R must be installed and started once through Battle.net.

## 2. Get the repo and find the folders

```sh
git clone https://github.com/antvelm/d2r-sp-tuned.git
cd d2r-sp-tuned
python3 .claude/skills/local-paths/find_paths.py --write     # Windows: python
```

This writes `LOCAL.md` with the folders of this machine. For each `OPEN` line, ask the user and run it again with `--set game=<folder>` (see `.claude/skills/local-paths/SKILL.md`).

Then set `game_dir` in `settings.toml` to the game folder (the one with `D2R.exe`). On Windows write it with forward slashes.

## 3. Build CascLib (reads the game's archive)

Use the same terminal for steps 3 and 4: they share the variables.

**Linux / SteamOS**

```sh
W="$HOME/.cache/sptuned"; mkdir -p "$W"
podman build -t sptuned-dev tools/dev
git clone --depth 1 https://github.com/ladislav-zezula/CascLib.git "$W/CascLib"
podman run --rm --security-opt label=disable -v "$W":/w -w /w/CascLib sptuned-dev sh -c \
  'cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_POLICY_VERSION_MINIMUM=3.5 && cmake --build build -j'
ls "$W/CascLib/build/libcasc.so"      # check
```

The image is about 2 GB. With a compiler and CMake on the system, run the `cmake` line without podman.

**Windows**: the commands are under "Quick start" in the [main README](README.md#quick-start). Result: `CascLib\build\Release\CascLib.dll`. Installing the build tools asks for administrator rights, so tell the user before you start it.

## 4. Extract the tables and icons

**Linux / SteamOS.** CascLib looks for a lowercase `data` folder, so give it a folder with links:

```sh
G="<game folder>"
mkdir -p "$W/game"; ln -sfn "$G/Data" "$W/game/data"; ln -sfn "$G/.build.info" "$W/game/.build.info"
python3 tools/casc_extract.py --game "$W/game" --dll "$W/CascLib/build/libcasc.so" \
  --filter "excel/" --filter "dataversionbuild" --filter "ui/layouts/" --filter "additionalstash/" \
  --filter "ui/items/misc/" --filter "ui/items/armor/" --filter "ui/items/weapon/" \
  --filter "hd/items/items.json" --out reference
```

**Windows (PowerShell).** No links needed:

```powershell
python tools/casc_extract.py --game "<game folder>" --dll "<CascLib folder>/build/Release/CascLib.dll" --filter "excel/" --filter "dataversionbuild" --filter "ui/layouts/" --filter "additionalstash/" --filter "ui/items/misc/" --filter "ui/items/armor/" --filter "ui/items/weapon/" --filter "hd/items/items.json" --out reference
```

**Check:** it ends with about 1600 files and `game version ... recorded`, and `reference/` is about 150 MB. `CascOpenStorage failed: 2` means a wrong game folder or, on Linux, missing links.

Shortcut: `reference/` can also be copied from the user's other machine if both have the same game version. Then skip step 3.

## 5. Build the mod

```sh
./bin/sptuned-tuner --build        # Windows: bin\sptuned-tuner.exe
./bin/sptuned-tuner --check
```

**Check:** `--build` ends with `mod written to <game_dir>/mods/SPTuned`, `--check` prints two `OK` lines. Read the warnings and pass them on, above all those about the stash, the cube and shared saves.

If the Windows program prints nothing, use `python build.py` and `python build.py --check`; they make the same files.

## 6. Launch options

The game needs `-mod SPTuned -txt` (with another `mod_name`, use that name).

Ask the user to add it in the Battle.net launcher: Diablo II: Resurrected → gear → Game Settings → Additional command line arguments. Keep what is already there, such as `-enablerespec`.

If there are launch options already, check them letter by letter: with a typo such as `-mods` the game may start without the mod, and with synced saves that can lose items.

If you do it yourself: exit Battle.net fully, make a copy of `Battle.net.config`, then add it to `Games.osi.AdditionalLaunchArguments`. The file is in `%APPDATA%\Battle.net\`, on Linux in the game's Proton prefix under `drive_c/users/steamuser/AppData/Roaming/Battle.net/`.

## 7. Put the tuner in Steam

First check if Steam already has an entry for `bin/sptuned-tuner` (`strings` on `shortcuts.vdf`, path in `LOCAL.md`; only read it). If so, skip this step.

- **SteamOS**, in Desktop Mode with Steam running: `steamos-add-to-steam "$PWD/bin/sptuned-tuner"`
- **Other systems**: Steam → Games → Add a Non-Steam Game → Browse → `bin/sptuned-tuner` (Windows: `bin/sptuned-tuner.exe`).

Don't edit `shortcuts.vdf` yourself. The program must stay in `bin/`: it finds the repo from there. Controller setup: [tuner/README.md](tuner/README.md#steam-deck-setup).

**Check with the user:** the tuner opens from Steam, the Crafting tab shows icons, and the game starts with the mod.

## 8. Only to change the tuner: compile it

**Linux / SteamOS**, with the image from step 3:

```sh
W="$HOME/.cache/sptuned"; mkdir -p "$W/cargo" "$W/target"
podman run --rm --security-opt label=disable -v "$PWD":/repo -v "$W":/w \
  -e CARGO_HOME=/w/cargo -e CARGO_TARGET_DIR=/w/target -w /repo/tuner sptuned-dev \
  sh -c 'cargo build --release && cargo test --release'
"$W/target/release/sptuned-tuner" --root "$PWD"
```

**Windows**: install Rust from https://rustup.rs, then `cargo build --release` and `cargo test --release` in `tuner/`.

Before changing anything read `CLAUDE.md`. Don't commit `bin/`: GitHub builds it.

## Later

- **Update:** close the tuner, `git pull --ff-only`, then `--build` again. If the pull stops because of `settings.toml`, show the user the difference; don't throw their settings away.
- **After a game patch:** steps 4 and 5 again. `--check` tells you when it is needed.

## Report back to the user

Run `find_paths.py --write` once more, so `LOCAL.md` knows about `reference/`, the image and the built mod.

Say which steps are done and checked, which settings are in use, every warning from the build, and what is left for them (launch options, Steam entry, first start). Put facts about this machine under Notes in `LOCAL.md`.
