# Repo rules

- **Always check in to main when done.** Every finished task (code builds, tests/checks pass) ends with a commit on `main` and `git push origin main`, without asking and without waiting to be reminded. This is standing permission for this repo. Don't push half-finished or failing work; say what's missing instead.
- The tuner app lives in `tuner/` (Rust). Run `cargo build --release` and `cargo test` there before pushing changes to it. Don't commit `bin/` by hand: CI rebuilds both binaries and commits them to `bin/` after each push that touches `tuner/`, so `git pull` after it finishes.
- **Ask and suggest first** on bigger features: use the `ask-suggest` skill (`.claude/skills/ask-suggest/`).
- **Two build implementations, keep them identical.** `build.py` + `tools/*.py` is the reference; `tuner/src/build/` is its Rust port, so the app needs no Python. Any change to drop logic, presets or the CHASE list goes into both, then `tuner/target/release/sptuned-tuner --parity` must print OK for every variant before pushing.
- **Helper agents**: always use them when work can run in parallel. The rule is in AGENTS.md: @AGENTS.md
- **Tell the Steam Deck when a build lands.** After a push that changes `tuner/`, wait for the CI run to finish (it commits the new binaries to `bin/`), then message the `sd` session (Claude on the Steam Deck, find it with ListAgents) to `git pull --ff-only` (settings.toml has local edits there; don't stash them) in `/home/deck/Documents/GitHub/d2r-sp-tuned` and restart any open tuner window.
- **New machine** (install, extract tables and icons, build): follow `INSTALL.md`. Update it when a setup step changes.
- **This machine's folders** (game, saves, Steam, built mod) are in `LOCAL.md`, git-ignored and different on each machine: @LOCAL.md. If it is missing or a path in it is wrong, use the `local-paths` skill: it finds the folders and asks for the rest. Never commit machine paths.
