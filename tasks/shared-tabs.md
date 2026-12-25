# Task: more shared stash tabs while playing (like PlugY)

Status: **waiting for the user to choose** (D2RLoader trial, or tab sets in the tuner). Written 2026-12-25. Nothing is built, and no loader has been downloaded or installed.

## What the user asked for

"I want a way to have multiple tabs runtime in shared stash, find a way for this to work and propose solutions."

So: more than 5 shared pages **inside the running game**, on a Steam Deck (Proton, offline, D2R 3.4.95032). The user reads best in plain, simple English.

## Short answer

- A data mod can't do it, and neither can extra pages in the stash file. The game shows 5 shared pages because of a number inside the running program.
- The only way to get more pages while playing is a program that changes the running game. D2RLoader does this today.
- Without such a program, the tuner could swap sets of 5 pages while the game is closed.

## Tested in the game (2026-12-25)

A stash copy with 10 extra empty pages (15 shared pages) was put in a separate save folder with one copied character.

- The game loaded it without an error the user reported, but showed **only 5 pages**.
- After Save and Exit the file still had all 17 pages (15 normal, 1 stacked runes/gems, 1 Chronicle) and the same size. The game did not delete the extra pages.
- **Not tested:** whether *items* on hidden pages survive. Only empty pages were tried.

## How it works inside

- **Stash file** (`ModernSharedStashSoftCoreV2.d2i`, page version 105): a chain of pages, each with a 64-byte header. Magic `55aa55aa` at 0, format at 4, version at 8, gold at 12, page length (u16, header included) at 16, page type at 20: 0 normal, 1 stacked runes/gems/materials, 2 Chronicle. An empty normal page is 68 bytes: the header, then `4A 4D 00 00`. The user's file has five type 0, one type 1, one type 2. There is no page count field, and no checksum was seen.
- **Page count** (from OpenLoader's notes on build **91923**, not checked in 95032): 3, plus an "extra shared tabs" number when it is above 0, plus 2 with Reign of the Warlock. The number is a signed 32-bit value at `+0xc96` in the launch settings block. The offset can differ in 95032.
- **No launch option found.** The option table in `D2R.exe` 95032 (0x38-byte records, `w` to `forcedesktop`, file offset 0x19d1bf0 to 0x19d2868) was listed, including short names. The highest offset any option writes is 0xb44, and no name is about tabs.
- **Layout files don't help.** `tabCount` in `bankexpansionlayouthd.json` counts categories (personal, shared, gems...), not shared pages. The left/right page arrows are already there. No page count was seen in the `excel/` tables.

## Options

### 1. D2RLoader (recommended if the user accepts the risks)

- Setting: `add_shared_tabs` under `[d2rcore.stash]` in `d2rloader/config/d2rloader.toml`, 0 to 995. Its notes warn of crashes above about 500 shared tabs. Restart the game after changing it.
- Ctrl/Shift clicks move through pages faster, and it makes its own save backups.
- Latest version seen: 1.4.2-beta (2026-12-21).
- Linux: another mod's guide reports 1.3.1-beta working in Lutris with D2R 3.4.0.95032 (Battle.net copy). It lists 1.4 under Wine, Steam copies and the Steam Deck as untested.
- Risks: closed source, so we can't check what it does. Untested with our 16x13 pages. Game updates can break it. Blizzard's EULA forbids unauthorized software; no ban reports were found, but that proves nothing. Offline only.
- Grail Tab's docs say that lowering `add_shared_tabs` makes the pages *and their items* disappear. Our test suggests that hidden pages stay in the file, but only for empty pages.

### 2. Tab sets in the tuner

- The tuner swaps the 5 shared pages for another saved set while D2R is closed. No outside program, low risk, but **not** while playing.
- `tuner/src/upgrade.rs` already has the safe parts: find the stash, refuse while D2R runs, back up, check the round trip, replace by rename.
- Keep the type 1 and type 2 pages from the live file, so runes, gems and the Chronicle never go back in time.
- An item must never exist in two sets or be lost: write the outgoing set safely before replacing the live file.

### 3. Our own loader (not recommended)

- A small program that writes the extra tabs number into the running game. Lots of work, the address must be found again after game updates, and it has the same EULA problem.
- OpenLoader (open source, v0.1.0) isn't ready for this: its packaging targets build 91923, it refuses unknown builds, and it needs patch tables that it doesn't ship.

## D2RLoader trial plan

Get the user's OK first: it runs a closed-source program and adds files to the game folder.

1. Close D2R. Make a fresh backup of the save folder.
2. Download the ZIP from the official site. Check the signature against the certificate thumbprint on its download page.
3. List what the ZIP contains. Back up any game file it would replace, and write down every file added so it can be removed.
4. Point the mod at the test saves: `"savepath": "SPTuned/"` in the installed `modinfo.json`.
5. Set `add_shared_tabs = 10`. Start `D2RLoader.exe` instead of `D2R.exe`, in the same Proton prefix.
6. The user checks: 15 pages, correct 16x13 grid, controller page arrows, a junk item on page 12 after a restart.
7. Start once **without** the loader, save and exit, then check with the loader that the junk item is still there.
8. Set `savepath` back to `"../"`. Use it on the real stash only if every step passed.

## State on the Steam Deck

- The mod is back on the normal characters (`savepath` is `"../"`).
- The test character and the 15-page stash are still in `Saved Games/Diablo II Resurrected/mods/SPTuned/` inside the Proton prefix. Delete them when this task is finished. `Settings.json`, `lootfilter.json` and the `.fltr`/`.ctlo` files there were made by the game, not by the test.
- Backup from before the test: `~/Documents/d2r-saves-backup-2026-12-25-tabtest`.
- **Save & build** in the tuner rewrites `modinfo.json` from `settings.toml`, which ends a test.

To add empty pages to a **copy** of a stash (never the live file):

```python
import sys
d = open(sys.argv[1], 'rb').read(); o = 0; pages = []
while o < len(d):
    n = int.from_bytes(d[o+16:o+18], 'little'); assert n >= 64
    pages.append(d[o:o+n]); o += n
assert o == len(d)
last = [i for i, p in enumerate(pages) if p[20] == 0][-1]
h = bytearray(pages[last][:64]); h[12:16] = bytes(4); h[16:18] = (68).to_bytes(2, 'little')
out = pages[:last+1] + [bytes(h) + b'JM\0\0'] * 10 + pages[last+1:]
open(sys.argv[2], 'wb').write(b''.join(out))
```

## Sources

- OpenLoader notes: [stash tabs](https://github.com/WyrdGames/D2R-OpenLoader/blob/HEAD/docs/specs/d2rcore-compat/stash-tabs.md), [saves](https://github.com/WyrdGames/D2R-OpenLoader/blob/HEAD/docs/specs/d2rcore-compat/saves.md)
- D2RLoader: [download](https://d2rloader.net/download.html), [changelog](https://d2rloader.net/changelog.html)
- [PD2 Resurrected on Linux](https://github.com/Project-Resurrected/pd2-resurrected/blob/HEAD/docs/linux.md) (the 3.4.95032 Wine report)
- [Grail Tab](https://github.com/clates/d2rloader-grail-tab) (a D2RLoader plugin that uses the extra tabs)
- [Players reporting that the older page trick broke](https://us.forums.blizzard.com/en/d2r/t/the-new-update-broke-modding/169778)
- [Blizzard EULA](https://www.blizzard.com/en-us/legal/fba4d00f-c7e4-4883-b8b9-1b4500a402ea/blizzard-end-user-license-agreement)
