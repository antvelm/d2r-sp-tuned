---
name: local-paths
description: Make or refresh LOCAL.md, the git-ignored list of this machine's folders (game, saves, Steam, built mod, tools). Use when LOCAL.md is missing, when a path in it doesn't exist any more, when something was moved or installed, or before work that needs the game, save or Steam folder.
---

# Folders of this machine

Every machine has other folders, and this repo is public. So paths live in `LOCAL.md` in the repo root: git-ignored, loaded through CLAUDE.md, made on each machine by this skill.

1. Run `python .claude/skills/local-paths/find_paths.py --write` (`python3` on Linux). It looks in the usual places on Windows, Linux and the Steam Deck and changes nothing but `LOCAL.md`. No Python: look in the same places yourself and write the file in the same form.
2. For every line with `OPEN, ask the developer`, ask with the AskUserQuestion tool, all in one call. Offer the folders that were found as options. Then run it again with the answers: `--write --set game=<folder> --set saves=<folder> --set steam=<folder>`. Answers are kept the next time. If the developer doesn't have it on this machine (no game on a build machine), leave the line open and write that under Notes.
3. Put anything else worth knowing about this machine under `## Notes`: what the Steam shortcuts start, which app id belongs to the game, where CascLib is. Running the script again keeps the notes. Check a fact before writing it.
4. No passwords, tokens, account ids or e-mail addresses, not in `LOCAL.md` either.

Never put paths from `LOCAL.md` into files that are committed; write `<game_dir>`, `<save folder>` and so on there.
