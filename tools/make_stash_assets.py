"""One-time helper: pack olegbl's Expanded Stash / Expanded Cube sprites into assets/olegbl/.

    git clone https://github.com/olegbl/d2rmm.mods   (used: d999b4b, ExpandedStash 1.16, ExpandedCube 1.5)
    python tools/make_stash_assets.py path/to/d2rmm.mods

Full sprites are stored zlib-compressed (<name>.sprite.z). Sprites that only differ
from another one in the Horadric Cube box are stored as that box alone
(assets/olegbl/patches/, positions in tools/stash.py PATCHES), which keeps the repo
~20 MB smaller. The files are MIT-licensed (assets/olegbl/LICENSE).
"""
import os
import shutil
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stash  # noqa: E402

FULL = {
    "ExpandedStash": ["global/ui/panel/stash/BasicStash_Expanded",
                      "global/ui/panel/stash/AdvancedStash_Expanded",
                      "global/ui/controller/panel/stash/v2/BasicStash_Expanded_Controller",
                      "global/ui/controller/panel/stash/v2/AdvancedStash_Expanded_Controller",
                      "global/ui/controller/panel/stash/v2/classic_stashpanelbg_expanded"],
    "ExpandedCube": ["global/ui/panel/horadric_cube/horadriccube_bg_expanded",
                     "global/ui/controller/panel/horadriccube/v2/horadriccubebg_expanded",
                     "global/ui/panel/stash/additionalstash/HoradricCubeCover"],
}
# patch name -> (mod, sprite it is cut from)
PATCH_SRC = {
    "cube_box": ("ExpandedCube", "global/ui/panel/stash/additionalstash/PANEL_AdditionalStash_Gems"),
    "stash_cube": ("ExpandedStash", "global/ui/panel/stash/AdvancedStash_Expanded_Cube"),
    "stash_cube_controller": ("ExpandedStash", "global/ui/controller/panel/stash/v2/AdvancedStash_Expanded_Cube_Controller"),
}


def main():
    src = sys.argv[1]
    out = os.path.join(stash.ROOT, "assets", "olegbl")
    for mod, names in FULL.items():
        for n in names:
            for lo in ("", ".lowend"):
                with open(os.path.join(src, mod, "hd", n + lo + ".sprite"), "rb") as f:
                    data = f.read()
                dest = os.path.join(out, mod, n + lo + ".sprite.z")
                os.makedirs(os.path.dirname(dest), exist_ok=True)
                with open(dest, "wb") as f:
                    f.write(zlib.compress(data, 9))
    for name, (mod, n) in PATCH_SRC.items():
        for lo in ("", ".lowend"):
            with open(os.path.join(src, mod, "hd", n + lo + ".sprite"), "rb") as f:
                img = stash.Sprite.parse(f.read())
            x, y, w, h = stash.PATCHES[name][1 if lo else 0]
            dest = os.path.join(out, "patches", name + lo + ".sprite.z")
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, "wb") as f:
                f.write(zlib.compress(img.crop(x, y, w, h).to_bytes(), 9))
    shutil.copy(os.path.join(src, "LICENSE"), os.path.join(out, "LICENSE"))
    print("assets written to", out)


if __name__ == "__main__":
    main()
