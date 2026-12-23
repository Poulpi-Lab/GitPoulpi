#!/usr/bin/env python3
"""Rebuilds the four upright and italic Adwaita Sans faces the desktop bundles.

    python3 -m venv /tmp/ft && /tmp/ft/bin/pip install fonttools==4.69.1
    /tmp/ft/bin/python scripts/adwaita-sans-static.py <upstream sans dir> [<out dir>]

The input is the `sans` folder of https://gitlab.gnome.org/GNOME/adwaita-fonts at tag 51.0: the variable
fonts AdwaitaSans-Regular.ttf and AdwaitaSans-Italic.ttf, checked by SHA-256. The output (by default the
desktop's assets/fonts) is Regular, Italic, Light and Medium as static fonts. The same input and fontTools
version give the same bytes.

What is done to each, and why:
- `varLib.instancer` pins `wght` (300, 400 or 500) and `opsz` (14, the default). At 400 and 14 these are the
  outlines and spacing the variable font has by default, which is all the Linux text system ever drew.
- The `STAT` table and name 25 (the PostScript prefix of variations) are dropped. With them DirectWrite
  files the face by its axes and does not find it under the family "Adwaita Sans", so on Windows every
  weight from Light to SemiBold was drawn with the SemiBold face, which has no such table.
- Light and Medium get the names of their weight.

Licence: SIL OFL 1.1, no Reserved Font Name, so the modified fonts keep the family name. The changes are
recorded in desktop/THIRD-PARTY-NOTICES.md. SemiBold, Bold and BoldItalic never had the table and are not
rebuilt.
"""

import hashlib
import pathlib
import sys

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

UPSTREAM = {
    "Regular": "8381c33b9a44f066f2b99dba3d416a2342891e28c956a35dfd8d16ee2987e6d4",
    "Italic": "a3dc55af75f746756596dca37f3ff7c0f0b015f2fd2e87f2cf0ef4a69d4f3015",
}
# face: (upstream file, wght)
FACES = {
    "Regular": ("Regular", 400),
    "Italic": ("Italic", 400),
    "Light": ("Regular", 300),
    "Medium": ("Regular", 500),
}


def rename(font, weight_name):
    """The names of a weight of its own: a legacy family of its own, the typographic family shared."""
    names = font["name"]
    family = "Adwaita Sans"
    for name_id, text in {
        1: f"{family} {weight_name}",
        2: "Regular",
        3: f"AdwaitaSans-{weight_name}",
        4: f"{family} {weight_name}",
        6: f"AdwaitaSans-{weight_name}",
        16: family,
        17: weight_name,
    }.items():
        names.setName(text, name_id, 3, 1, 0x409)


def main():
    src = pathlib.Path(sys.argv[1])
    out = pathlib.Path(
        sys.argv[2]
        if len(sys.argv) > 2
        else pathlib.Path(__file__).parent.parent / "desktop/crates/gitpoulpi-desktop/assets/fonts"
    )
    for name, sha in UPSTREAM.items():
        data = (src / f"AdwaitaSans-{name}.ttf").read_bytes()
        if hashlib.sha256(data).hexdigest() != sha:
            sys.exit(f"AdwaitaSans-{name}.ttf is not the file of tag 51.0")
    for face, (upstream, wght) in FACES.items():
        # The timestamp of the source is kept: the output only depends on the input.
        font = TTFont(src / f"AdwaitaSans-{upstream}.ttf", recalcTimestamp=False)
        font = instancer.instantiateVariableFont(font, {"wght": wght, "opsz": 14})
        font["OS/2"].usWeightClass = wght
        if face != upstream:
            rename(font, face)
        del font["STAT"]
        font["name"].removeNames(nameID=25)
        path = out / f"AdwaitaSans-{face}.ttf"
        font.save(path)
        print(path.name, hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
