# Repo rules

- **Push to main when done.** When a task is finished (code builds, tests/checks pass), commit the work on `main` and `git push origin main` without asking. This is standing permission for this repo. Don't push half-finished or failing work; say what's missing instead.
- The tuner app lives in `tuner/` (Rust). Run `cargo build --release` and `cargo test` there before pushing changes to it. Don't commit `bin/` by hand: CI rebuilds both binaries and commits them to `bin/` after each push that touches `tuner/`, so `git pull` after it finishes.
- **Ask and suggest first** on bigger features: use the `ask-suggest` skill (`.claude/skills/ask-suggest/`).
- **Two build implementations, keep them identical.** `build.py` + `tools/*.py` is the reference; `tuner/src/build/` is its Rust port, so the app needs no Python. Any change to drop logic, presets or the CHASE list goes into both, then `tuner/target/release/sptuned-tuner --parity` must print OK for every variant before pushing.
- **Use subagents when they help**: for independent pieces of work that can run in parallel (porting or reviewing separate modules, checking several files or platforms), or wide reading where only the conclusion matters. Small, sequential work stays in the main session.
