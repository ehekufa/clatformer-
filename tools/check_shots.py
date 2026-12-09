#!/usr/bin/env python3
"""Check the rendered screen previews: eight files, all 1280x720."""

import pathlib
import sys

from PIL import Image

shots = sorted(pathlib.Path(sys.argv[1]).glob("*.png"))
expected = {"menu", "pause", "play", "jump", "boost", "tip", "later", "result"}
missing = expected - {p.stem for p in shots}
assert not missing, f"missing screens: {sorted(missing)}"
for path in shots:
    size = Image.open(path).size
    assert size == (1280, 720), f"{path} is {size}"
print("screens:", ", ".join(p.stem for p in shots))
