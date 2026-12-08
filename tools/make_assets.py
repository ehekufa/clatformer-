#!/usr/bin/env python3
"""Clatformer asset pipeline (Ran + raylib version).

Everything the game shows is derived from the hand-drawn PNGs in the repository
root -- the artwork is the user's, this script only cuts it into pieces a
raylib atlas can sample:

  ground.png  4x4 atlas (cells of 125x125). Row 0 already contains the grass
              cap and the stepped dirt edge, so those cells are the level
              surface; rows 1..3 are flat dirt and become the interior, with a
              whisper of deterministic speckle so large areas do not read as
              one flat slab of colour.
  stone.png   copied straight through as a 4x4 atlas for deep rock and for
              solid blocks.
  player (standing).png                     -> frame 0 "stand"
  player (animation with the first one together).png
                                            -> the shorter pose; squashed and
              bobbed into the run / jump / fall frames
  icon.png    cropped to its content and squared -> window icon

and synthesises the tiny sound effects plus the subset fonts.

Usage:  python3 tools/make_assets.py
"""

import math
import os
import struct
import wave
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_IMG = os.path.join(ROOT, "assets", "img")
OUT_SFX = os.path.join(ROOT, "assets", "sfx")
OUT_FONT = os.path.join(ROOT, "assets", "fonts")

STANDING = os.path.join(ROOT, "player (standing).png")
ANIMATED = os.path.join(ROOT, "player (animation with the first one together).png")

# ---------------------------------------------------------------------------
# minimal PNG io
# ---------------------------------------------------------------------------


def png_load(path):
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", path
    i, idat, w, h, colortype = 8, b"", 0, 0, 6
    while i < len(data):
        (ln,) = struct.unpack(">I", data[i : i + 4])
        typ = data[i + 4 : i + 8]
        chunk = data[i + 8 : i + 8 + ln]
        i += 12 + ln
        if typ == b"IHDR":
            w, h, _bd, colortype = struct.unpack(">IIBB", chunk[:10])
        elif typ == b"IDAT":
            idat += chunk
        elif typ == b"IEND":
            break
    raw = zlib.decompress(idat)
    ch = {0: 1, 2: 3, 4: 2, 6: 4}[colortype]
    stride = w * ch
    out = bytearray()
    prev = bytearray(stride)
    p = 0
    for _y in range(h):
        f = raw[p]
        p += 1
        line = bytearray(raw[p : p + stride])
        p += stride
        if f == 1:
            for x in range(ch, stride):
                line[x] = (line[x] + line[x - ch]) & 255
        elif f == 2:
            for x in range(stride):
                line[x] = (line[x] + prev[x]) & 255
        elif f == 3:
            for x in range(stride):
                a = line[x - ch] if x >= ch else 0
                line[x] = (line[x] + ((a + prev[x]) >> 1)) & 255
        elif f == 4:
            for x in range(stride):
                a = line[x - ch] if x >= ch else 0
                b = prev[x]
                c = prev[x - ch] if x >= ch else 0
                pp = a + b - c
                pa, pb, pc = abs(pp - a), abs(pp - b), abs(pp - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[x] = (line[x] + pr) & 255
        out += line
        prev = line
    if ch == 4:
        return w, h, bytes(out)
    rgba = bytearray(w * h * 4)
    for i in range(w * h):
        if ch == 3:
            rgba[i * 4 : i * 4 + 3] = out[i * 3 : i * 3 + 3]
        elif ch == 2:
            g = out[i * 2]
            rgba[i * 4 : i * 4 + 3] = bytes((g, g, g))
        else:
            g = out[i]
            rgba[i * 4 : i * 4 + 3] = bytes((g, g, g))
        rgba[i * 4 + 3] = 255
    return w, h, bytes(rgba)


def png_save(path, w, h, rgba):
    raw = b"".join(b"\x00" + rgba[y * w * 4 : (y + 1) * w * 4] for y in range(h))

    def chunk(typ, payload):
        return (
            struct.pack(">I", len(payload))
            + typ
            + payload
            + struct.pack(">I", zlib.crc32(typ + payload) & 0xFFFFFFFF)
        )

    blob = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "wb").write(blob)
    print("  wrote", os.path.relpath(path, ROOT), f"{w}x{h}", f"{len(blob)} bytes")


def rnd(x, y, salt=0):
    """Deterministic value noise in [0, 1)."""
    n = (x * 374761393 + y * 668265263 + salt * 1274126177) & 0xFFFFFFFF
    n = (n ^ (n >> 13)) * 1274126177 & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65536.0


# ---------------------------------------------------------------------------
# terrain atlases
# ---------------------------------------------------------------------------

CELL = 125  # source pixels per tile cell
ATLAS = 500  # 4x4 cells


def copy_cell(src, sw, out, dw, col, row, srow, scol):
    for y in range(CELL):
        s = ((srow * CELL + y) * sw + scol * CELL) * 4
        d = ((row * CELL + y) * dw + col * CELL) * 4
        out[d : d + CELL * 4] = src[s : s + CELL * 4]


def build_ground():
    """Ground atlas: row 0 is the surface (the user's grass + stepped edge),
    rows 1..3 are interior dirt with a light deterministic speckle."""
    sw, sh, px = png_load(os.path.join(ROOT, "ground.png"))
    out = bytearray(ATLAS * ATLAS * 4)
    for col in range(4):
        copy_cell(px, sw, out, ATLAS, col, 0, 0, col)
    for row in range(1, 4):
        for col in range(4):
            copy_cell(px, sw, out, ATLAS, col, row, row, col)
    # speckle only the interior cells, keeping the artwork's own brown
    for row in range(1, 4):
        for y in range(CELL):
            for x in range(CELL):
                o = ((row * CELL + y) * ATLAS + x) * 4
                r, g, b = out[o], out[o + 1], out[o + 2]
                n = rnd(x, y + row * CELL, 7)
                if n > 0.995:
                    k = 1.28  # pebble
                elif n > 0.955:
                    k = 0.86
                elif n > 0.62:
                    k = 0.97 + 0.06 * rnd(x // 2, y // 2, 11)
                else:
                    continue
                out[o] = min(255, int(r * k))
                out[o + 1] = min(255, int(g * k))
                out[o + 2] = min(255, int(b * k))
    png_save(os.path.join(OUT_IMG, "ground.png"), ATLAS, ATLAS, bytes(out))

    sw, sh, spx = png_load(os.path.join(ROOT, "stone.png"))
    # stone.png is 500x500 already: use it as the 4x4 atlas, glitches cleaned
    stone = bytearray(spx)
    fixed = 0
    for i in range(0, len(stone), 4):
        r, g, b = stone[i], stone[i + 1], stone[i + 2]
        if abs(r - b) > 60 or (r > 150 and b > 150):
            stone[i] = stone[i + 1] = stone[i + 2] = 109
            fixed += 1
    print(f"  stone: cleaned {fixed} glitch pixels")
    png_save(os.path.join(OUT_IMG, "stone.png"), sw, sh, bytes(stone))


# ---------------------------------------------------------------------------
# player sprite sheet
# ---------------------------------------------------------------------------

# Geometry of the hand-drawn art, in its own 500x500 pixel space. Both files
# share the same horizontal placement; only the feet differ, because the
# second drawing is the shortened "crouch" pose.
SRC_FEET_X = 245.0
SRC_TOP_Y = 53.0
SRC_FEET_Y_STAND = 367.5
SRC_FEET_Y_ANIM = 344.5
SRC_BODY_SPLIT = 198.0  # head bottom / body top

ART_UNITS = 2.6  # how tall the hero is in game units (tiles)
PXU = 52.0  # sprite sheet pixels per game unit: sharp at a 720p view

SHADOW = (200, 200, 255)  # lavender shadow baked into the art

# frame = (source, name, vertical bob in game units, head sx, head sy)
# Frame 0 is the untouched standing pose: that is the idle sprite.
FRAMES = [
    ("stand", "stand", 0.000, 1.00, 1.00),
    ("anim", "run_a", 0.075, 1.04, 0.95),
    ("anim", "run_b", 0.000, 0.97, 1.03),
    ("anim", "run_c", 0.075, 1.04, 0.95),
    ("anim", "jump", 0.150, 0.94, 1.07),
    ("anim", "fall", 0.020, 1.00, 1.05),
]


def sample(src, w, h, x, y):
    if x < 0 or y < 0 or x >= w or y >= h:
        return (0, 0, 0, 0)
    o = (int(y) * w + int(x)) * 4
    r, g, b, a = src[o : o + 4]
    if a == 0:
        return (0, 0, 0, 0)
    if (r, g, b) == SHADOW:  # drop the baked-in shadow, the game draws its own
        return (0, 0, 0, 0)
    return (r, g, b, a)


def build_player_strip():
    sw, sh, stand = png_load(STANDING)
    aw, ah, anim = png_load(ANIMATED)
    srcs = {"stand": (stand, sw, sh, SRC_FEET_Y_STAND), "anim": (anim, aw, ah, SRC_FEET_Y_ANIM)}
    span = SRC_FEET_Y_STAND - SRC_TOP_Y  # tallest frame drives the cell size
    units_per_src = ART_UNITS / span
    cell_w = int(round(280.0 * units_per_src * PXU))
    cell_h = int(round((span + 12.0) * units_per_src * PXU))
    strip_w = cell_w * len(FRAMES)
    out = bytearray(strip_w * cell_h * 4)
    body_top_units = ART_UNITS - (SRC_FEET_Y_STAND - SRC_BODY_SPLIT) * units_per_src

    for fi, (which, _name, lift, sx, sy) in enumerate(FRAMES):
        src, w, h, feet_y = srcs[which]
        pivot_y = body_top_units * 0.35
        for j in range(cell_h):
            for i in range(cell_w):
                ux = (i + 0.5) / PXU - (cell_w / PXU) * 0.5
                uy = (cell_h - j - 0.5) / PXU  # up is positive, feet at 0
                # output = (source - pivot) * scale + pivot + lift
                in_head = uy > body_top_units + lift
                uy -= lift
                if in_head:
                    uy = (uy - pivot_y) / sy + pivot_y
                    ux /= sx
                sxp = SRC_FEET_X + ux / units_per_src
                syp = feet_y - uy / units_per_src
                r, g, b, a = sample(src, w, h, sxp, syp)
                o = (j * strip_w + fi * cell_w + i) * 4
                if a:
                    out[o : o + 4] = bytes((r, g, b, a))

    png_save(os.path.join(OUT_IMG, "player.png"), strip_w, cell_h, bytes(out))
    print(f"  player cells: {cell_w}x{cell_h}, {len(FRAMES)} frames")
    return cell_w, cell_h


def build_icon():
    w, h, px = png_load(os.path.join(ROOT, "icon.png"))
    x0, y0, x1, y1 = w, h, 0, 0
    for y in range(h):
        for x in range(w):
            if px[(y * w + x) * 4 + 3] > 0:
                x0, y0 = min(x0, x), min(y0, y)
                x1, y1 = max(x1, x), max(y1, y)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    half = max(x1 - x0, y1 - y0) / 2 + 4
    side = 128
    out = bytearray(side * side * 4)
    for j in range(side):
        for i in range(side):
            sx = cx - half + (i + 0.5) / side * half * 2
            sy = cy - half + (j + 0.5) / side * half * 2
            r, g, b, a = sample(px, w, h, sx, sy)
            o = (j * side + i) * 4
            out[o : o + 4] = bytes((r, g, b, a))
    png_save(os.path.join(OUT_IMG, "icon.png"), side, side, bytes(out))


# ---------------------------------------------------------------------------
# sound effects
# ---------------------------------------------------------------------------

SR = 44100


def env(t, dur, attack=0.005, release=0.6):
    a = min(1.0, t / attack) if attack > 0 else 1.0
    r = math.exp(-t / (dur * release))
    return a * r


def tone(freq_fn, dur, wave_fn, vol=0.5):
    n = int(SR * dur)
    buf = []
    phase = 0.0
    for i in range(n):
        t = i / SR
        phase += freq_fn(t) / SR
        buf.append(wave_fn(phase) * env(t, dur) * vol)
    return buf


def write_wav(path, samples, vol=0.9):
    n = len(samples)
    frames = bytearray()
    for s in samples:
        v = max(-1.0, min(1.0, s * vol))
        frames += struct.pack("<h", int(v * 32000))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with wave.open(path, "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(SR)
        f.writeframes(bytes(frames))
    print("  wrote", os.path.relpath(path, ROOT), f"{n / SR:.2f}s")


def build_sfx():
    sq = lambda p: 1.0 if (p % 1.0) < 0.5 else -1.0
    tri = lambda p: 4.0 * abs((p % 1.0) - 0.5) - 1.0
    sine = lambda p: math.sin(2 * math.pi * (p % 1.0))

    write_wav(
        os.path.join(OUT_SFX, "jump.wav"),
        tone(lambda t: 330 + 620 * t / 0.16, 0.16, sq, 0.28),
    )
    # the double jump is a rising airy swoosh: triangle + a touch of square
    whoosh = tone(lambda t: 420 + 2200 * t / 0.30, 0.30, lambda p: 0.75 * tri(p) + 0.25 * sq(p), 0.24)
    whoosh += tone(lambda t: 900 + 3000 * t / 0.30, 0.30, sine, 0.08)
    write_wav(os.path.join(OUT_SFX, "boost.wav"), whoosh)
    write_wav(
        os.path.join(OUT_SFX, "land.wav"),
        tone(lambda t: 170 - 500 * t, 0.12, tri, 0.5),
    )
    coin = tone(lambda t: 988 if t < 0.07 else 1319, 0.22, sq, 0.18)
    coin += tone(lambda t: 1976 if t < 0.07 else 2637, 0.22, sine, 0.12)
    write_wav(os.path.join(OUT_SFX, "coin.wav"), coin)
    notes = [523, 659, 784, 1047, 1319]
    win = []
    for k, f in enumerate(notes):
        win += tone(lambda t, f=f: f, 0.16, lambda p: 0.6 * sq(p) + 0.4 * sine(p), 0.2)
    write_wav(os.path.join(OUT_SFX, "win.wav"), win)
    write_wav(
        os.path.join(OUT_SFX, "checkpoint.wav"),
        tone(lambda t: 1175 + 300 * t, 0.25, lambda p: 0.5 * sine(p) + 0.5 * tri(p), 0.3),
    )
    # falling into a pit / losing a life: a short, soft "oops", not a scare
    hurt = tone(lambda t: 300 - 620 * t, 0.34, lambda p: 0.6 * tri(p) + 0.4 * sine(p), 0.30)
    hurt += tone(lambda t: 150 - 260 * t, 0.34, sine, 0.14)
    write_wav(os.path.join(OUT_SFX, "hurt.wav"), hurt)


# ---------------------------------------------------------------------------
# fonts (already subset with Cyrillic + ASCII in assets/fonts)
# ---------------------------------------------------------------------------

GLYPHS = (
    "".join(chr(c) for c in range(0x20, 0x7F))
    + "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ"
    + "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"
    + "«»—–…•·×→↑★♥▲▼◀▶№°"
)

SOURCE_FONTS = "/tmp/fonts"
FONT_PAIRS = [
    ("Montserrat-ExtraBold.ttf", "display.ttf"),
    ("Montserrat-SemiBold.ttf", "ui.ttf"),
]


def build_fonts():
    """Subset Montserrat to ASCII + Cyrillic + arrows/star symbols."""
    if not os.path.isdir(SOURCE_FONTS):
        print("  ! source fonts missing in /tmp/fonts, keeping assets/fonts as is")
        return
    try:
        from fontTools import subset
    except ImportError:
        print("  ! fonttools not installed, keeping assets/fonts as is")
        return
    for src, dst in FONT_PAIRS:
        path = os.path.join(SOURCE_FONTS, src)
        if not os.path.exists(path):
            print("  ! missing", path)
            continue
        font = subset.load_font(path, subset.Options())
        opts = subset.Options()
        opts.layout_features = ["*"]
        opts.name_IDs = ["*"]
        opts.name_legacy = True
        opts.notdef_outline = True
        opts.recalc_bounds = True
        ss = subset.Subsetter(options=opts)
        ss.populate(text=GLYPHS)
        ss.subset(font)
        out_path = os.path.join(OUT_FONT, dst)
        os.makedirs(OUT_FONT, exist_ok=True)
        subset.save_font(font, out_path, opts)
        print(
            "  wrote",
            os.path.relpath(out_path, ROOT),
            f"{os.path.getsize(out_path) // 1024} KiB",
        )


def main():
    print("player sprite sheet:")
    build_player_strip()
    print("terrain atlases:")
    build_ground()
    build_icon()
    print("sound effects:")
    build_sfx()
    print("fonts:")
    build_fonts()


if __name__ == "__main__":
    main()
