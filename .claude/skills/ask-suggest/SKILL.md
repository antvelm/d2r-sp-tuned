---
name: ask-suggest
description: Before building a new feature, tool or app in this repo (anything bigger than a small fix), ask the user the few decisions that change the result and suggest useful extras as options. Use at the start of any feature request, new app/page/part, or design change.
---

# Ask and suggest before building

The user wants to be asked, and offered ideas, before a bigger piece of work starts.

1. Look around first (README, settings.toml, the code the request touches) so the questions are specific to this repo, not generic.
2. Ask with the AskUserQuestion tool, one call, 2-4 questions. Each question is a real decision that changes what you build (distribution, scope, behaviour, defaults). Put your recommended option first with "(Recommended)".
3. Always include one multi-select question of **suggested extras**: 3-4 concrete features the user didn't ask for but would likely want (undo/backups, auto-detection, presets, checks, quality-of-life). Each option says in one line what it does.
4. Don't ask what the code or a sensible default already answers; pick it and mention it.
5. After the answers, build without asking again. Small fixes and follow-ups skip this skill.
6. When done, follow CLAUDE.md (push to main).
