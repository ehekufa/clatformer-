#!/usr/bin/env python3
"""Render a `.scene` manifest (dumped by `clatformer --dump-scene`) into a PNG.

The game itself draws with macroquad; this script exists only so the layout can
be checked during development without a GPU. It understands the handful of
primitives the game uses in its scene dump:

  {"w":288,"h":162,"scale":4,"nodes":[
     {"t":"rect","x":..,"y":..,"w":..,"h":..,"c":[r,g,b,a],"r":7}
     {"t":"text","s":"HI","size":20,"x":..,"y":..,"c":[..],"font":"display",
      "align":"center|left|right|spaced"}
     {"t":"tex","src":"img/grass.png","sx":0,"sy":0,"sw":124,"sh":124,
      "x":..,"y":..,"w":..,"h":..,"flip":true}
     {"t":"window","x":..,"y":..,"w":..,"h":..}  -- copies tex.png into a rect
  ]}

Text is drawn with the real Montserrat fonts found in assets/fonts.
"""

import json
import math
import os
import sys

from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONTS = {
    "display": os.path.join(ROOT, "assets", "fonts", "display.ttf"),
    "ui": os.path.join(ROOT, "assets", "fonts", "ui.ttf"),
}
_tex_cache = {}
_font_cache = {}


def font(kind, size):
    key = (kind, size)
    if key not in _font_cache:
        _font_cache[key] = ImageFont.truetype(FONTS.get(kind, FONTS["ui"]), max(4, int(size)))
    return _font_cache[key]


def tex(path):
    if path not in _tex_cache:
        _tex_cache[path] = Image.open(path).convert("RGBA")
    return _tex_cache[path]


def col(c):
    return (int(c[0]), int(c[1]), int(c[2]), int(c[3]) if len(c) > 3 else 255)


def draw_node(dr, img, n, S):
    t = n["t"]
    if t == "rect":
        x, y, w, h = (n["x"] * S, n["y"] * S, n["w"] * S, n["h"] * S)
        c = col(n["c"])
        r = n.get("r", 0) * S
        if c[3] == 0:
            return
        if r > 0.5:
            dr.rounded_rectangle([x, y, x + w, y + h], radius=r, fill=c)
        else:
            dr.rectangle([x, y, x + w, y + h], fill=c)
    elif t == "outline":
        x, y, w, h = (n["x"] * S, n["y"] * S, n["w"] * S, n["h"] * S)
        dr.rounded_rectangle([x, y, x + w, y + h], radius=n.get("r", 0) * S,
                             outline=col(n["c"]), width=max(1, int(n.get("th", 2) * S)))
    elif t == "text":
        f = font(n.get("font", "ui"), n["size"] * S)
        c = col(n["c"])
        s = n["s"]
        align = n.get("align", "left")
        if align == "spaced":
            spacing = n.get("spacing", 2) * S
            widths = [dr.textlength(ch, font=f) for ch in s]
            total = sum(widths) + spacing * max(0, len(s) - 1)
            x = n["x"] * S
            if n.get("center"):
                x -= total / 2
            for ch, w in zip(s, widths):
                dr.text((x, n["y"] * S), ch, font=f, fill=c, anchor="lm")
                x += w + spacing
        else:
            anchor = {"left": "lm", "center": "mm", "right": "rm"}[align]
            x = n["x"] * S
            y = n["y"] * S
            if n.get("center") and align == "left":
                anchor = "mm"
            dr.text((x, y), s, font=f, fill=c, anchor=anchor)
    elif t == "tex":
        path = os.path.join(ROOT, "assets", n["src"])
        img_t = tex(path)
        sx, sy, sw, sh = n["sx"], n["sy"], n["sw"], n["sh"]
        crop = img_t.crop((int(sx), int(sy), int(sx + sw), int(sy + sh)))
        W = max(1, int(round(n["w"] * S)))
        H = max(1, int(round(n["h"] * S)))
        crop = crop.resize((W, H), Image.BILINEAR)
        if n.get("flip"):
            crop = crop.transpose(Image.FLIP_LEFT_RIGHT)
        img.alpha_composite(crop, (int(round(n["x"] * S)), int(round(n["y"] * S))))
    elif t == "window":
        path = os.path.join(ROOT, "assets", "img", "_window.png")
        if os.path.exists(path):
            wimg = Image.open(path).convert("RGBA")
            W = max(1, int(round(n["w"] * S)))
            H = max(1, int(round(n["h"] * S)))
            wimg = wimg.resize((W, H), Image.BILINEAR)
            img.alpha_composite(wimg, (int(round(n["x"] * S)), int(round(n["y"] * S))))


def main():
    if len(sys.argv) < 3:
        print("usage: mockup.py scene.json out.png")
        return
    scene = json.load(open(sys.argv[1]))
    S = int(scene.get("scale", 4))
    W, H = int(scene["w"]), int(scene["h"])
    img = Image.new("RGBA", (W * S, H * S), col(scene.get("bg", [10, 12, 20, 255])))
    dr = ImageDraw.Draw(img)
    for n in scene["nodes"]:
        draw_node(dr, img, n, S)
    img.convert("RGB").save(sys.argv[2])
    print("wrote", sys.argv[2], img.size)


if __name__ == "__main__":
    main()
