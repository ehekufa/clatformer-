#!/usr/bin/env python3
"""Render a Clatformer scene dump to a PNG, without a GPU.

`CLATFORMER_TEST=headless CLATFORMER_CAPTURE=1 ./clatformer` does not open a
window: the drawing shims in game/present.c write every primitive they would
have handed to raylib into a small JSON file (menu/play/jump/boost/later).
This script turns those files back into pictures, so the layout can be looked
at (and checked in CI) on a machine with no GL, no X11 and no window server.

    python3 tools/render_scene.py /tmp/build/menu /tmp/build/menu.png
    python3 tools/render_scene.py /tmp/build/*.json docs/shots/
"""

import json
import os
import sys

from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "assets", "img")
FONTS = {
    "display": os.path.join(ROOT, "assets", "fonts", "display.ttf"),
    "ui": os.path.join(ROOT, "assets", "fonts", "ui.ttf"),
}

_tex_cache = {}
_font_cache = {}


def texture(path):
    key = os.path.basename(path)
    if key not in _tex_cache:
        _tex_cache[key] = Image.open(os.path.join(ASSETS, key)).convert("RGBA")
    return _tex_cache[key]


def font(kind, size):
    size = max(6, int(round(size)))
    key = (kind, size)
    if key not in _font_cache:
        _font_cache[key] = ImageFont.truetype(FONTS[kind], size)
    return _font_cache[key]


def color(c):
    r, g, b, a = c
    return (int(r), int(g), int(b), int(a))


def layer(size):
    return Image.new("RGBA", size, (0, 0, 0, 0))


def rounded(size, box, radius, fill):
    img = layer(size)
    if radius < 0.5:
        ImageDraw.Draw(img).rectangle(box, fill=fill)
    else:
        ImageDraw.Draw(img).rounded_rectangle(box, radius=radius, fill=fill)
    return img


def draw_rect(canvas, n):
    x, y, w, h = n["x"], n["y"], n["w"], n["h"]
    if w <= 0 or h <= 0:
        return
    box = (round(x), round(y), round(x + w), round(y + h))
    img = layer(canvas.size)
    ImageDraw.Draw(img).rectangle(box, fill=color(n["c"]))
    canvas.alpha_composite(img)


def draw_tri(canvas, n):
    p = n["p"]
    img = layer(canvas.size)
    ImageDraw.Draw(img).polygon([(p[0], p[1]), (p[2], p[3]), (p[4], p[5])], fill=color(n["c"]))
    canvas.alpha_composite(img)


def draw_ellipse(canvas, n):
    if n["w"] <= 0 or n["h"] <= 0:
        return
    box = (round(n["x"]), round(n["y"]), round(n["x"] + n["w"]), round(n["y"] + n["h"]))
    img = layer(canvas.size)
    ImageDraw.Draw(img).ellipse(box, fill=color(n["c"]))
    canvas.alpha_composite(img)


def draw_ring(canvas, n):
    x, y, w, h = n["x"], n["y"], n["w"], n["h"]
    if w <= 0 or h <= 0:
        return
    radius = min(n.get("r", 0.0), w / 2, h / 2)
    width = max(1, int(round(n.get("th", 2.0))))
    box = (round(x), round(y), round(x + w), round(y + h))
    img = layer(canvas.size)
    ImageDraw.Draw(img).rounded_rectangle(box, radius=radius, outline=color(n["c"]), width=width)
    canvas.alpha_composite(img)


def draw_gradient(canvas, n):
    x, y, w, h = n["x"], n["y"], n["w"], n["h"]
    if w <= 0 or h <= 0:
        return
    h_px = max(1, int(round(h)))
    strip = Image.new("RGBA", (1, h_px))
    c1, c2 = n["c1"], n["c2"]
    px = strip.load()
    for i in range(h_px):
        k = i / max(1, h_px - 1)
        px[0, i] = tuple(round(c1[j] + (c2[j] - c1[j]) * k) for j in range(4))
    strip = strip.resize((max(1, int(round(w))), h_px), Image.NEAREST)
    canvas.alpha_composite(strip, (round(x), round(y)))


def draw_text(canvas, n):
    f = font(n.get("font", "ui"), n["size"])
    img = layer(canvas.size)
    ImageDraw.Draw(img).text((n["x"], n["y"]), n["s"], font=f, fill=color(n["c"]))
    canvas.alpha_composite(img)


def draw_tex(canvas, n):
    src = texture(n["src"])
    sx, sy = int(n["sx"]), int(n["sy"])
    sw, sh = int(round(n["sw"])), int(round(n["sh"]))
    if sw <= 0 or sh <= 0:
        return
    piece = src.crop((sx, sy, sx + sw, sy + sh))
    w, h = int(round(n["w"])), int(round(n["h"]))
    if w <= 0 or h <= 0:
        return
    piece = piece.resize((w, h), Image.NEAREST)
    canvas.alpha_composite(piece, (round(n["x"]), round(n["y"])))


DRAW = {"rect": draw_rect, "ell": draw_ellipse, "ring": draw_ring, "grad": draw_gradient,
        "tri": draw_tri, "text": draw_text, "tex": draw_tex}


def render(path):
    scene = json.load(open(path, encoding="utf-8"))
    scale = scene.get("scale", 1.0) or 1.0
    canvas = Image.new("RGBA", (int(scene["w"] * scale), int(scene["h"] * scale)), (8, 14, 28, 255))
    for n in scene["nodes"]:
        fn = DRAW.get(n["t"])
        if fn:
            fn(canvas, n)
    return canvas.convert("RGB")


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 1
    src = argv[1]
    if len(argv) > 2 and (len(argv) > 3 or argv[2].endswith(("/", os.sep))):
        out_dir = argv[2]
        os.makedirs(out_dir, exist_ok=True)
        render(src).save(os.path.join(out_dir, os.path.basename(src).replace(".json", "") + ".png"))
    else:
        dst = argv[2] if len(argv) > 2 else (os.path.splitext(src)[0] + ".png")
        render(src).save(dst)
        print(dst)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
