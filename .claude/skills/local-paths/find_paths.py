#!/usr/bin/env python3
"""Finds this machine's folders for LOCAL.md. Only reads, except LOCAL.md with --write.

    python find_paths.py                         # show what it finds
    python find_paths.py --write                 # write LOCAL.md in the repo root
    python find_paths.py --write --set game=PATH # use an answer from the developer

Keys for --set: game, saves, steam. Answers are kept, also the "## Notes" part of LOCAL.md.
"""
import argparse
import datetime
import os
import platform
import re
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
OUT = REPO / "LOCAL.md"
SUB = "Diablo II Resurrected"
WIN = os.name == "nt"
HOME = Path.home()
NOTES = "## Notes"
ANSWER = "(set by hand)"


def subdirs(p):
    try:
        return sorted(x for x in p.iterdir() if x.is_dir())
    except OSError:
        return []


def unique(paths):
    out = []
    for p in paths:
        try:
            r = p.resolve()  # ~/.steam is a link: don't list a folder twice
        except OSError:
            continue
        if r not in out:
            out.append(r)
    return out


def setting(key):
    try:
        text = (REPO / "settings.toml").read_text(encoding="utf-8")
    except OSError:
        return None
    m = re.search(rf"""^{key}\s*=\s*["']([^"']*)["']""", text, re.M)
    return m[1] if m else None


def steam_dirs():
    if WIN:
        c = [Path(os.environ.get(v, "C:/Program Files (x86)")) / "Steam" for v in ("ProgramFiles(x86)", "ProgramFiles")]
    else:
        c = [HOME / ".local/share/Steam", HOME / ".steam/steam", HOME / ".var/app/com.valvesoftware.Steam/data/Steam"]
    return unique(p for p in c if (p / "steamapps").is_dir())


def prefixes(steam):
    """Proton and Wine prefixes (the folders with drive_c)."""
    if WIN:
        return []
    libs = [s / "steamapps" for s in steam]
    for media in ("/run/media", "/run/media/" + HOME.name, "/media", "/media/" + HOME.name):
        for d in subdirs(Path(media)):
            libs += [d / "steamapps", d / "SteamLibrary/steamapps"]
    c = [HOME / ".wine"]
    for parent in [x / "compatdata" for x in libs] + [HOME / "Games", HOME / "Games/Heroic/Prefixes"]:
        for d in subdirs(parent):
            c += [d, d / "pfx"]
    return unique(p for p in c if (p / "drive_c").is_dir())


def games(pfx):
    c = []
    if setting("game_dir"):
        c.append(Path(setting("game_dir")))
    for base in (HOME, HOME / "Documents", HOME / "Games", HOME / "Desktop"):
        c.append(base / SUB)
        if base != HOME:
            c += [d / SUB for d in subdirs(base)]
    if WIN:
        for drive in "CDEFG":
            c += [Path(f"{drive}:/{d}") / SUB for d in ("", "Games", "Program Files (x86)", "Program Files")]
    for p in pfx:
        c += [p / "drive_c" / d / SUB for d in ("Program Files (x86)", "Program Files")]
    return unique(p for p in c if (p / "D2R.exe").is_file())


def saves(pfx):
    if WIN:
        c = [HOME / "Saved Games" / SUB]
    else:
        c = [u / "Saved Games" / SUB for p in pfx for u in subdirs(p / "drive_c/users")]
    return unique(p for p in c if p.is_dir())


def tools():
    out = [f"{t}: `{shutil.which(t)}`" if shutil.which(t) else f"{t}: not installed" for t in ("git", "gh", "cargo", "podman")]
    if shutil.which("podman"):
        try:
            r = subprocess.run(["podman", "image", "exists", "sptuned-dev"], capture_output=True, timeout=20)
            out.append("build image `sptuned-dev`: " + ("there" if r.returncode == 0 else "not there, see tasks/crafting-tab.md"))
        except (OSError, subprocess.TimeoutExpired):
            pass
    return out


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--set", action="append", default=[], metavar="KEY=PATH")
    a = ap.parse_args()

    old = OUT.read_text(encoding="utf-8") if OUT.is_file() else ""
    keys = {"game": "Game", "saves": "Real saves", "steam": "Steam"}
    given = {}
    for k, title in keys.items():
        m = re.search(rf"^- {title}: `(.+)` {re.escape(ANSWER)}$", old, re.M)
        if m and Path(m[1]).is_dir():
            given[k] = Path(m[1])
    for s in a.set:
        k, _, v = s.partition("=")
        if k not in keys or not Path(v).expanduser().is_dir():
            sys.exit(f"--set {s}: need one of {', '.join(keys)} and a folder that exists")
        given[k] = Path(v).expanduser()

    steam = [given["steam"]] if "steam" in given else steam_dirs()
    pfx = prefixes(steam)
    found = {
        "game": [given["game"]] if "game" in given else games(pfx),
        "saves": [given["saves"]] if "saves" in given else saves(pfx),
        "steam": steam,
    }
    name = setting("mod_name") or "SPTuned"
    lines = [
        "# Folders on this machine",
        "",
        f"Made by the `local-paths` skill on {datetime.date.today()}, {platform.system()}. Git-ignored: never commit it.",
        "Don't edit this part, it is written again. Own remarks go under Notes.",
        "",
        f"- Repo: `{REPO}`",
    ]
    ask = []
    for k, title in keys.items():
        mark = f" {ANSWER}" if k in given else ""
        lines += [f"- {title}: `{p}`{mark}" for p in found[k]]
        if len(found[k]) != 1 and not (k == "steam" and WIN):
            ask.append(f"{k}: " + ("not found" if not found[k] else f"{len(found[k])} found, which one is in use?"))
    for g in found["game"]:
        mod = g / "mods" / name / f"{name}.mpq"
        lines.append(f"- Built mod: `{mod}`" + ("" if mod.is_dir() else " (not built yet)"))
    for s in found["saves"]:
        if (s / ".stfolder").exists():
            lines.append("- The saves are synced with Syncthing: close D2R on every machine before anything writes there")
    for s in steam:
        lines.append(f"- Steam shortcuts (binary, only read): `{s / 'userdata'}/<account>/config/shortcuts.vdf`")
    ref = REPO / "reference/data/global/excel/cubemain.txt"
    lines.append("- Vanilla tables in `reference/`: " + ("there" if ref.is_file() else "missing, see README.md"))
    lines += [f"- {t}" for t in tools()]
    lines += [f"- OPEN, ask the developer: {x}" for x in ask]
    notes = old[old.index(NOTES):] if NOTES in old else NOTES + "\n"
    text = "\n".join(lines) + "\n\n" + notes
    print(text)
    if a.write:
        OUT.write_text(text, encoding="utf-8")
        print(f"written: {OUT}")


if __name__ == "__main__":
    main()
