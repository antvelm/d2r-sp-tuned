# Repo rules

- **Push to main when done.** When a task is finished (code builds, tests/checks pass), commit the work on `main` and `git push origin main` without asking. This is standing permission for this repo. Don't push half-finished or failing work; say what's missing instead.
- The tuner app lives in `tuner/` (Rust). Run `cargo build --release` there before pushing changes to it.
- **Ask and suggest first** on bigger features: use the `ask-suggest` skill (`.claude/skills/ask-suggest/`).
