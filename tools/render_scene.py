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
import math
import os
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFont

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
    radius = min(n.get("r", 0.0), w / 2, h / 2)
    if radius >= 0.5:
        paint_round(canvas, box, radius, n["c"])
        return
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
    width = max(1.0, float(n.get("th", 2.0)))
    box = (round(x), round(y), round(x + w), round(y + h))
    if radius >= 0.5:
        paint_round(canvas, box, radius, n["c"], stroke=width)
        return
    img = layer(canvas.size)
    ImageDraw.Draw(img).rounded_rectangle(box, radius=radius, outline=color(n["c"]), width=int(width))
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


def shape_mask(w, h, radius, inset=0.0, ss=3):
    """Anti-aliased rounded-rectangle mask of size w x h.

    Pillow fills a rounded rectangle without any smoothing, so the corners
    come out as steps. Drawing the shape `ss` times bigger and scaling it down
    turns the coverage of the downscale into a soft edge, which is exactly
    what raylib's own rounded-box code produces. `inset` pulls the outline in
    (and shrinks the radius by the same amount) so the same mask can serve as
    the inner side of a stroke.
    """
    w = max(1, int(math.ceil(w)))
    h = max(1, int(math.ceil(h)))
    big = Image.new("L", (w * ss, h * ss), 0)
    r = max(0.0, (radius - inset) * ss)
    ImageDraw.Draw(big).rounded_rectangle(
        (inset * ss, inset * ss, w * ss - 1 - inset * ss, h * ss - 1 - inset * ss),
        radius=r, fill=255)
    return big.resize((w, h), Image.LANCZOS)


def paint_round(canvas, box, radius, colour, stroke=0.0):
    """Fill (or stroke) a rounded rectangle with a smooth edge.

    The colour's own alpha is multipied into the mask and the result is
    alpha-composited, so a half-transparent slab really blends with what is
    under it instead of replacing it."""
    w, h = box[2] - box[0], box[3] - box[1]
    if w <= 0 or h <= 0:
        return
    mask = shape_mask(w, h, radius)
    if stroke > 0.0:
        mask = ImageChops.subtract(mask, shape_mask(w, h, radius, inset=stroke))
    r, g, b, a = color(colour)
    if a < 255:
        mask = mask.point(lambda v: (v * a) // 255)
    layer_img = Image.new("RGBA", mask.size, (r, g, b, 255))
    layer_img.putalpha(mask)
    canvas.alpha_composite(layer_img, (int(round(box[0])), int(round(box[1]))))


def heavy(canvas, n):
    """Cheap anti-aliasing for the polygon layers (triangles, mostly).

    Pillow draws polygons without any smoothing, so a pad arrow or a heart
    comes out with hard steps while the rounded boxes next to it are smooth.
    The shape is drawn a few times of size and scaled back down; on the flat
    fills this game uses the result is a clean edge at a fraction of the cost
    of a full-canvas supersample."""
    ss = 3
    big = layer((canvas.size[0] * ss, canvas.size[1] * ss))
    k = dict(n)
    k["p"] = [v * ss for v in n["p"]]
    draw_tri(big, k)
    canvas.alpha_composite(big.resize(canvas.size, Image.LANCZOS))


DRAW = {"rect": draw_rect, "ell": draw_ellipse, "ring": draw_ring, "grad": draw_gradient,
        "tri": heavy, "text": draw_text, "tex": draw_tex}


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
