#!/usr/bin/env python3
"""Clatformer asset pipeline.

Takes the hand-made PNGs from the repository root and produces:

  assets/img/player_strip.png   -- 6 animation frames in one row
                                   (stand, run x3, jump, fall)
  assets/img/grass.png          -- top 52 px of ground.png (tiles horizontally)
  assets/img/dirt.png           -- rest of ground.png (tiles horizontally)
  assets/img/stone.png          -- stone.png with the magenta glitch blocks removed
  assets/img/icon.png           -- small window icon (RGBA, cropped + scaled)
  assets/sfx/*.wav              -- tiny procedurally generated sound effects

and, if `fonttools` is installed, cyrillic+ascii subsets of Montserrat into
assets/fonts/ (see assets/fonts/OFL.txt for the licence).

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

# --------------------------------------------------------------------------
# minimal PNG io
# --------------------------------------------------------------------------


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
    # expand to rgba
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


# --------------------------------------------------------------------------
# player sprite sheet
# --------------------------------------------------------------------------

# geometry of the hand drawn standing sprite (in its 500x500 pixel space)
SRC_FEET_Y = 367.5      # bottom edge of the red body
SRC_FEET_X = 245.0      # horizontal centre of the character
SRC_TOP_Y = 49.0        # top of the dark hair
SRC_BODY_BOTTOM_Y = 198.0  # top of the red body / bottom of the head
ART_UNITS = 2.6         # how tall the character must be, in game units (tiles)
UNITS_PER_SRC = ART_UNITS / (SRC_FEET_Y - SRC_TOP_Y)
PXU = 26.0              # sprite sheet pixels per game unit
CELL_W_SRC = 320.0      # crop width in source pixels
CELL_H_SRC = 330.0      # crop height in source pixels
SHADOW = (200, 200, 255)  # lavender shadow colour used in the source art

# frame = (name, body lift in units, head sx scale, head sy scale)
# The lift is a *bob* of a few hundredths of a tile: the whole sprite is only
# 2.6 units tall, so anything bigger pushes it out of its cell.
FRAMES = [
    ("stand", 0.000, 1.00, 1.00),
    ("run_a", 0.070, 1.03, 0.97),
    ("run_b", 0.115, 0.99, 1.02),
    ("run_c", 0.070, 1.03, 0.97),
    ("jump", 0.130, 0.96, 1.05),
    ("fall", 0.000, 1.00, 1.04),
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


def build_player_strip(src, w, h):
    cell_w = int(round(CELL_W_SRC * UNITS_PER_SRC * PXU))
    cell_h = int(round(CELL_H_SRC * UNITS_PER_SRC * PXU))
    strip_w = cell_w * len(FRAMES)
    out = bytearray(strip_w * cell_h * 4)

    body_top_units = ART_UNITS - (SRC_FEET_Y - SRC_BODY_BOTTOM_Y) * UNITS_PER_SRC

    for fi, (_name, lift, sx, sy) in enumerate(FRAMES):
        pivot_y = body_top_units * 0.35  # squash/stretch around the body middle
        for j in range(cell_h):
            for i in range(cell_w):
                ux = (i + 0.5) / PXU - (cell_w / PXU) * 0.5
                uy = (cell_h - j - 0.5) / PXU  # up is positive, feet at 0

                # This loop walks the *output* cell, so the pose has to be
                # undone to find the source pixel:
                #   output = (source - pivot) * scale + pivot + lift
                #     =>   source = (output - lift - pivot) / scale + pivot
                in_head = uy > body_top_units + lift
                uy -= lift
                if in_head:
                    uy = (uy - pivot_y) / sy + pivot_y
                    ux /= sx

                sxp = SRC_FEET_X + ux / UNITS_PER_SRC
                syp = SRC_FEET_Y - uy / UNITS_PER_SRC
                r, g, b, a = sample(src, w, h, sxp, syp)
                o = (j * strip_w + fi * cell_w + i) * 4
                if a:
                    out[o : o + 4] = bytes((r, g, b, a))

    png_save(os.path.join(OUT_IMG, "player_strip.png"), strip_w, cell_h, bytes(out))
    return cell_w, cell_h


# --------------------------------------------------------------------------
# terrain
# --------------------------------------------------------------------------


TILE_PX = 124  # texels per world unit (tile) at scale 1


def build_terrain():
    """Flat 1-unit tiles: grass cap on top, dirt body, stone for deep rock.

    Everything is derived from the source PNGs in the repo root, but with a
    little deterministic texture added so large areas of ground do not read as
    a flat slab of colour.
    """
    w, h, px = png_load(os.path.join(ROOT, "ground.png"))

    # the grass band of the source is flat in its left ~10%: use those columns as
    # the repeating tile so the surface never jumps between tiles
    flat_cols = [46, 47, 48, 49]
    grass_rows = 52
    cap_h = int(TILE_PX * 0.34)

    def rnd(x, y, salt=0):
        """Deterministic value noise in [0, 1)."""
        n = (x * 374761393 + y * 668265263 + salt * 1274126177) & 0xFFFFFFFF
        n = (n ^ (n >> 13)) * 1274126177 & 0xFFFFFFFF
        return ((n ^ (n >> 16)) & 0xFFFF) / 65536.0

    tile = bytearray(TILE_PX * TILE_PX * 4)
    for y in range(TILE_PX):
        for x in range(TILE_PX):
            o = (y * TILE_PX + x) * 4
            if y < cap_h:
                sy = y * grass_rows / cap_h
                c = px[(int(sy) * w + flat_cols[x % len(flat_cols)]) * 4 :][:4]
                # darker lip where the grass meets the dirt
                if y > cap_h - 7:
                    k = 1.0 - (cap_h - y) / 7.0
                    c = bytes(
                        (int(c[0] * (1 - 0.35 * k)), int(c[1] * (1 - 0.35 * k)),
                         int(c[2] * (1 - 0.35 * k)), 255)
                    )
            else:
                # dirt with soft speckles and a few pebbles
                base = 0.86 + 0.28 * rnd(x // 3, y // 3, 1)
                n = rnd(x, y, 2)
                if n > 0.988:
                    base *= 1.45  # pebble
                elif n > 0.93:
                    base *= 0.82
                c = bytes(
                    (
                        min(255, int(131 * base)),
                        min(255, int(88 * base)),
                        min(255, int(28 * base)),
                        255,
                    )
                )
            tile[o : o + 4] = c
    png_save(os.path.join(OUT_IMG, "grass.png"), TILE_PX, TILE_PX, bytes(tile))

    # pure dirt: a darker, calmer version of the same body
    dirt = bytearray()
    for y in range(TILE_PX):
        for x in range(TILE_PX):
            base = 0.78 + 0.26 * rnd(x // 4, y // 4, 3)
            n = rnd(x, y, 4)
            if n > 0.99:
                base *= 1.35
            elif n > 0.94:
                base *= 0.88
            dirt += bytes(
                (
                    min(255, int(118 * base)),
                    min(255, int(78 * base)),
                    min(255, int(26 * base)),
                    255,
                )
            )
    png_save(os.path.join(OUT_IMG, "dirt.png"), TILE_PX, TILE_PX, bytes(dirt))

    sw, sh, spx = png_load(os.path.join(ROOT, "stone.png"))
    # crop a calm patch of stone.png, clean the magenta glitches, add mortar
    patch = bytearray()
    fixed = 0
    for y in range(TILE_PX):
        for x in range(TILE_PX):
            i = ((y + 240) * sw + x) * 4
            r, g, b, a = spx[i : i + 4]
            if abs(r - b) > 60 or (r > 150 and b > 150):
                r = g = b = 109
                fixed += 1
            # brick pattern: two rows of blocks per tile
            row = y * 2 // TILE_PX
            off = 0 if row % 2 == 0 else TILE_PX // 4
            mortar = (y % (TILE_PX // 2) < 3) or ((x + off) % (TILE_PX // 2) < 3)
            k = 0.72 if mortar else 1.0
            shade = 0.92 + 0.12 * rnd(x // 3, y // 3, 5)
            patch += bytes(
                (
                    int(r * k * shade),
                    int(g * k * shade),
                    int(b * k * shade),
                    255,
                )
            )
    print(f"  stone: cleaned {fixed} glitch pixels")
    png_save(os.path.join(OUT_IMG, "stone.png"), TILE_PX, TILE_PX, bytes(patch))


def build_icon():
    w, h, px = png_load(os.path.join(ROOT, "icon.png"))
    # the icon is a wordmark with transparent bands: crop to its content
    x0, y0, x1, y1 = w, h, 0, 0
    for y in range(h):
        for x in range(w):
            if px[(y * w + x) * 4 + 3] > 0:
                x0, y0 = min(x0, x), min(y0, y)
                x1, y1 = max(x1, x), max(y1, y)
    # square it around the centre so the taskbar icon is not squashed
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    half = max(x1 - x0, y1 - y0) / 2 + 4
    side = 64
    out = bytearray(side * side * 4)
    for j in range(side):
        for i in range(side):
            sx = cx - half + (i + 0.5) / side * half * 2
            sy = cy - half + (j + 0.5) / side * half * 2
            r, g, b, a = sample(px, w, h, sx, sy)
            o = (j * side + i) * 4
            out[o : o + 4] = bytes((r, g, b, a))
    png_save(os.path.join(OUT_IMG, "icon.png"), side, side, bytes(out))


# --------------------------------------------------------------------------
# sound effects
# --------------------------------------------------------------------------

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

    # jump: quick upward blip
    write_wav(
        os.path.join(OUT_SFX, "jump.wav"),
        tone(lambda t: 330 + 620 * t / 0.16, 0.16, sq, 0.28),
    )
    # land: soft low thud
    write_wav(
        os.path.join(OUT_SFX, "land.wav"),
        tone(lambda t: 170 - 500 * t, 0.12, tri, 0.5),
    )
    # coin: two-note chime
    coin = tone(lambda t: 988 if t < 0.07 else 1319, 0.22, sq, 0.18)
    coin += tone(lambda t: 1976 if t < 0.07 else 2637, 0.22, sine, 0.12)
    write_wav(os.path.join(OUT_SFX, "coin.wav"), coin)
    # hurt: falling growl
    write_wav(
        os.path.join(OUT_SFX, "hurt.wav"),
        tone(lambda t: 300 * math.exp(-4 * t), 0.34, sq, 0.22),
    )
    # win: little arpeggio
    notes = [523, 659, 784, 1047, 1319]
    win = []
    for k, f in enumerate(notes):
        win += tone(lambda t, f=f: f, 0.16, lambda p: 0.6 * sq(p) + 0.4 * sine(p), 0.2)
    write_wav(os.path.join(OUT_SFX, "win.wav"), win)
    # checkpoint: gentle ping
    write_wav(
        os.path.join(OUT_SFX, "checkpoint.wav"),
        tone(lambda t: 1175 + 300 * t, 0.25, lambda p: 0.5 * sine(p) + 0.5 * tri(p), 0.3),
    )


# --------------------------------------------------------------------------
# fonts
# --------------------------------------------------------------------------

GLYPHS = (
    "".join(chr(c) for c in range(0x20, 0x7F))
    + "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ"
    + "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"
    + "«»—–…•·×→↑★♥▲▼◀▶№°"
)


def build_fonts():
    src_dir = "/tmp/fonts"
    pairs = [
        ("Montserrat-ExtraBold.ttf", "display.ttf"),
        ("Montserrat-SemiBold.ttf", "ui.ttf"),
    ]
    if not os.path.isdir(src_dir):
        print("  ! source fonts missing in /tmp/fonts, skipping subsetting")
        return
    try:
        from fontTools import subset
    except ImportError:
        print("  ! fonttools not installed, skipping subsetting")
        return
    for src, dst in pairs:
        path = os.path.join(src_dir, src)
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
    pw, ph, src = png_load(os.path.join(ROOT, "player (standing).png"))
    build_player_strip(src, pw, ph)
    print("terrain:")
    build_terrain()
    build_icon()
    print("sound effects:")
    build_sfx()
    print("fonts:")
    build_fonts()


if __name__ == "__main__":
    main()
