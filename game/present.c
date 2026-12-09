// Clatformer • window, input, sound, and every pixel on the screen.
//
// The rules, the level layout and the physics live in main.rn. This file owns
// raylib: it opens the window, samples keyboard / mouse / touch, and draws the
// sky, the hills, the tiles cut from the player's own art, the hero and a
// Cloudline-style interface -- rounded cards, a HUD pill, big touch pads.
//
// Everything is drawn inside a 1280x720 virtual canvas scaled to the window,
// so the layout is identical on a phone and on a 4K monitor.
#include "raylib.h"
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>

#define VIEW_W 1280
#define VIEW_H 720
#define PPU 45.0f        // screen pixels per 100 cm (one tile)
#define ROWS 16          // the level is exactly one screen tall

static const Color ink = {20, 28, 54, 255};
static const Color cream = {255, 248, 231, 255};
static const Color mint = {126, 240, 205, 255};
static const Color sun = {255, 205, 112, 255};
static const Color coral = {255, 121, 110, 255};
static const Color lilac = {178, 176, 246, 255};
static const Color sky_top = {74, 176, 255, 255};
static const Color sky_mid = {140, 212, 255, 255};
static const Color sky_low = {206, 240, 255, 255};

typedef struct {
    float x, y;       // world position, cm
    float vx, vy;     // cm per frame
    float life, size;
    int kind;
    Color color;
} Spark;

static Spark sparks[256];
static int spark_count;

static int W = VIEW_W, H = VIEW_H;
static float U = 1.0f, ox = 0.0f, oy = 0.0f;
static int headless, frame, capture;
static FILE *scene;
static int scene_first = 1;
static const char *pending_shot;
static const char *tex_hint = "ground";
static float cam_override = -1.0f;  /* capture only: park the view somewhere */
static int cap_result;              /* capture only: the finished screen */

static const char *shot_name(int f) {
    switch (f) {
    case 1: return "menu";
    case 50: return "pause";
    case 150: return "play";
    case 300: return "jump";
    case 330: return "boost";
    case 278: return "tip";    /* the double-jump lesson, fully on screen */
    case 420: return "later";
    case 663: return "result";
    default: return NULL;
    }
}



static Font face, small_face;
static Texture2D tex_ground, tex_stone, tex_player;
static Sound snd[8];

static float cam_target, cam, shake;
static float hero_x = 300, hero_y = 1200, hero_vx, hero_vy;
static int hero_look = 1, hero_grounded = 1;

static int view_mode, n_coins, n_total, n_score, n_lives, n_best, n_seconds;
static int steps = 1, action, jump_edge, jump_down, axis_state;
static int touch_jump, touch_jump_was, touch_axis;

static void DBG(const char *m) { if (capture) fprintf(stderr, "DBG %s\n", m); }

// layout in virtual pixels
static Rectangle pad_left, pad_right, pad_jump, btn_pause;
static Rectangle btn_play, btn_hint, card_title, card_tip, btn_r_again, btn_r_home;
static Rectangle btn_resume, btn_restart, btn_home, btn_again;

static int mobile(void) {
#if defined(__ANDROID__)
    return 1;
#else
    return 0;
#endif
}

static float clampf(float v, float lo, float hi) { return fminf(hi, fmaxf(lo, v)); }
static unsigned rnd(unsigned x) {
    x ^= x >> 16; x *= 0x7feb352dU; x ^= x >> 15; x *= 0x846ca68bU; return x ^ (x >> 16);
}
static float randf(unsigned x) { return (rnd(x) & 0xffff) / 65535.0f; }

static unsigned char *asset(const char *name, int *size) {
#if defined(__ANDROID__)
    return LoadFileData(name, size);
#else
    char path[4096];
    int n = snprintf(path, sizeof path, "%s%s", GetApplicationDirectory(), name);
    return (n > 0 && n < (int)sizeof path) ? LoadFileData(path, size) : NULL;
#endif
}


// ---------------------------------------------------------------------------
// drawing shims. Every primitive goes through one of these: in a real run they
// call raylib, in "capture" mode they append a node to the scene JSON. Keeping
// the call sites identical means the preview is drawn by the same code path
// that ships.
// ---------------------------------------------------------------------------


static void cjson(char *out, size_t n, Color c) {
    snprintf(out, n, "[%d,%d,%d,%d]", (int)c.r, (int)c.g, (int)c.b, (int)c.a);
}

static void node_begin(void) { if (!scene) return; if (!scene_first) fputc(',', scene); scene_first = 0; fputc('{', scene); }
static void node_end(void) { if (scene) fputc('}', scene); }

static void d_rect(float x, float y, float w, float h, Color c) {
    if (capture && !scene) return;
    if (scene) {
        char col[32]; cjson(col, sizeof col, c);
        node_begin(); fprintf(scene, "\"t\":\"rect\",\"x\":%.2f,\"y\":%.2f,\"w\":%.2f,\"h\":%.2f,\"c\":%s,\"r\":0", x, y, w, h, col); node_end();
        return;
    }
    DrawRectangleRec((Rectangle){x, y, w, h}, c);
}

// raylib does the rounding itself (DrawRectangleRounded), which is a real
// vector curve: it turns the corner into an arc and picks the segment count
// from the radius, so the edge stays smooth instead of showing stairs. All
// this shim has to do is hand it the corner radius in its own units.
static float roundness(float w, float h, float radius) {
    float min = w < h ? w : h;
    if (min <= 0.0f || radius <= 0.0f) return 0.0f;
    float k = 2.0f * radius / min;   /* 1.0 is a full pill */
    if (k > 1.0f) k = 1.0f;
    return k;
}

static void d_round(float x, float y, float w, float h, float radius, Color c) {
    if (capture && !scene) return;
    if (scene) {
        char col[32]; cjson(col, sizeof col, c);
        node_begin(); fprintf(scene, "\"t\":\"rect\",\"x\":%.2f,\"y\":%.2f,\"w\":%.2f,\"h\":%.2f,\"c\":%s,\"r\":%.2f", x, y, w, h, col, radius); node_end();
        return;
    }
    float k = roundness(w, h, radius);
    if (k <= 0.0f) { DrawRectangleRec((Rectangle){x, y, w, h}, c); return; }
    DrawRectangleRounded((Rectangle){x, y, w, h}, k, 0, c);   /* 0 = pick the segments for this radius */
}

static void d_ring(float x, float y, float w, float h, float radius, float thick, Color c) {
    if (capture && !scene) return;
    if (scene) {
        char col[32]; cjson(col, sizeof col, c);
        node_begin(); fprintf(scene, "\"t\":\"ring\",\"x\":%.2f,\"y\":%.2f,\"w\":%.2f,\"h\":%.2f,\"c\":%s,\"r\":%.2f,\"th\":%.2f", x, y, w, h, col, radius, thick); node_end();
        return;
    }
    float k = roundness(w, h, radius);
    if (k <= 0.0f) { DrawRectangleLinesEx((Rectangle){x, y, w, h}, thick, c); return; }
    DrawRectangleRoundedLinesEx((Rectangle){x, y, w, h}, k, 0, thick, c);
}

static void d_gradv(float x, float y, float w, float h, Color top, Color bottom) {
    if (capture && !scene) return;
    if (scene) {
        char c1[32], c2[32];
        cjson(c1, sizeof c1, top);
        cjson(c2, sizeof c2, bottom);
        node_begin();
        fprintf(scene, "\"t\":\"grad\",\"x\":%.2f,\"y\":%.2f,\"w\":%.2f,\"h\":%.2f,\"c1\":%s,\"c2\":%s",
                x, y, w, h, c1, c2);
        node_end();
        return;
    }
    DrawRectangleGradientV((int)x, (int)y, (int)w, (int)h, top, bottom);
}

static void d_ellipse(float cx, float cy, float rx, float ry, Color c) {
    if (capture && !scene) return;
    if (scene) {
        char col[32]; cjson(col, sizeof col, c);
        node_begin(); fprintf(scene, "\"t\":\"ell\",\"x\":%.2f,\"y\":%.2f,\"w\":%.2f,\"h\":%.2f,\"c\":%s", cx - rx, cy - ry, rx * 2, ry * 2, col); node_end();
        return;
    }
    DrawEllipse((int)cx, (int)cy, rx, ry, c);
}

static void d_circle(float cx, float cy, float r, Color c) { d_ellipse(cx, cy, r, r, c); }
static void d_circle_at(Vector2 p, float r, Color c) { d_ellipse(p.x, p.y, r, r, c); }
static void d_glow(float cx, float cy, float r, Color c) {
    if (capture && !scene) return;
    if (scene) {
        for (int i = 4; i >= 1; --i) d_circle(cx, cy, r * (float)i / 4.0f, Fade(c, c.a / 255.0f * 0.16f));
        return;
    }
#if defined(RAYLIB_VERSION_MAJOR) && RAYLIB_VERSION_MAJOR < 6
    DrawCircleGradient((int)cx, (int)cy, r, Fade(c, 0.45f), BLANK);
#else
    DrawCircleGradient((Vector2){cx, cy}, r, Fade(c, 0.45f), BLANK);
#endif
}

static void d_ring_circle(float cx, float cy, float r, Color c) {
    if (capture && !scene) return;
    if (scene) {
        char col[32]; cjson(col, sizeof col, c);
        node_begin(); fprintf(scene, "\"t\":\"ring\",\"x\":%.2f,\"y\":%.2f,\"w\":%.2f,\"h\":%.2f,\"c\":%s,\"r\":%.2f,\"th\":3.00", cx - r, cy - r, r * 2, r * 2, col, r); node_end();
        return;
    }
    DrawCircleLines((int)cx, (int)cy, r, c);
}

static void d_tri(float x1, float y1, float x2, float y2, float x3, float y3, Color c) {
    if (capture && !scene) return;
    if (scene) {
        char col[32]; cjson(col, sizeof col, c);
        node_begin();
        fprintf(scene, "\"t\":\"tri\",\"p\":[%.2f,%.2f,%.2f,%.2f,%.2f,%.2f],\"c\":%s", x1, y1, x2, y2, x3, y3, col);
        node_end();
        return;
    }
    // raylib only fills counter-clockwise triangles; the call sites are
    // written "left to right", so flip the winding when it is the other way
    float wind = (x2 - x1) * (y3 - y1) - (x3 - x1) * (y2 - y1);
    if (wind > 0.0f) DrawTriangle((Vector2){x1, y1}, (Vector2){x3, y3}, (Vector2){x2, y2}, c);
    else DrawTriangle((Vector2){x1, y1}, (Vector2){x2, y2}, (Vector2){x3, y3}, c);
}

static void d_text(const char *text, float x, float y, float size, Color c, int display, float spacing) {
    if (capture && !scene) return;
    if (scene) {
        char col[32]; cjson(col, sizeof col, c);
        node_begin();
        fprintf(scene, "\"t\":\"text\",\"s\":\"");
        for (const char *p = text; *p; ++p) {
            if (*p == '"' || *p == '\\') fputc('\\', scene);
            fputc(*p, scene);
        }
        fprintf(scene, "\",\"x\":%.2f,\"y\":%.2f,\"size\":%.2f,\"c\":%s,\"font\":\"%s\",\"sp\":%.3f", x, y, size, col, display ? "display" : "ui", spacing);
        node_end();
        return;
    }
    DrawTextEx(display ? face : small_face, text, (Vector2){x, y}, size, size * spacing, c);
}

static void d_tex(Texture2D tex, float sx, float sy, float sw, float sh, float x, float y, float w, float h) {
    if (capture && !scene) return;
    if (scene) {
        char name[32];
        snprintf(name, sizeof name, "img/%s.png", tex_hint);
        node_begin();
        fprintf(scene, "\"t\":\"tex\",\"src\":\"%s\",\"sx\":%.1f,\"sy\":%.1f,\"sw\":%.1f,\"sh\":%.1f,\"x\":%.2f,\"y\":%.2f,\"w\":%.2f,\"h\":%.2f",
                name, sx, sy, sw, sh, x, y, w, h);
        node_end();
        return;
    }
    DrawTexturePro(tex, (Rectangle){sx, sy, sw, sh}, (Rectangle){x, y, w, h}, (Vector2){0, 0}, 0, WHITE);
}

// ---------------------------------------------------------------------------
// primitives, in the Cloudline idiom
// ---------------------------------------------------------------------------

static Font text_face(float size) { return size < 30.0f ? small_face : face; }
static void text(const char *s, float x, float y, float size, Color c) {
    // text_face() picks the display face from 30 px up, the ui face below it
    d_text(s, x, y, size, c, size >= 30.0f, 0.04f);
}
static float text_width(const char *s, float size) {
    if (capture) return (float)strlen(s) * size * 0.56f;  /* stand-in for a GPU-less run */
    return MeasureTextEx(text_face(size), s, size, size * 0.04f).x;
}
static void center(const char *s, float x, float y, float size, Color c) {
    text(s, x - text_width(s, size) * 0.5f, y, size, c);
}
static void panel(Rectangle r, Color bg, Color rim) {
    float k = r.width < r.height ? r.width : r.height;
    d_round(r.x, r.y, r.width, r.height, k * 0.22f, bg);
    d_ring(r.x, r.y, r.width, r.height, k * 0.22f, 2.0f, rim);
}
static int inside(Vector2 p, Rectangle r) { return CheckCollisionPointRec(p, r); }

// ---------------------------------------------------------------------------
// resources
// ---------------------------------------------------------------------------

// raylib loads only 0x20..0x7E unless it is handed a codepoint list, and the
// whole interface is in Russian, so spell the glyph set out
static const char *GLYPHS =
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`"
    "abcdefghijklmnopqrstuvwxyz{|}~"
    "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя"
    "«»—–…•·×→↑★♥▲▼◀▶№°";

static int utf8_to_cp(const char *s, int *out, int cap) {
    int n = 0;
    const unsigned char *p = (const unsigned char *)s;
    while (*p && n < cap) {
        int cp, extra;
        if (*p < 0x80) { cp = *p; extra = 0; }
        else if ((*p & 0xE0) == 0xC0) { cp = *p & 0x1F; extra = 1; }
        else if ((*p & 0xF0) == 0xE0) { cp = *p & 0x0F; extra = 2; }
        else if ((*p & 0xF8) == 0xF0) { cp = *p & 0x07; extra = 3; }
        else { ++p; continue; }
        ++p;
        for (int i = 0; i < extra && *p; ++i, ++p) cp = (cp << 6) | (*p & 0x3F);
        out[n++] = cp;
    }
    return n;
}

static void load_art(void) {
    int n = 0;
    // no GL context in capture mode: the texture ids stay zero and every
    // draw_* call routes to the scene writer instead
    if (capture) { face = (Font){0}; small_face = (Font){0}; return; }
    int cps[512];
    int cp_count = utf8_to_cp(GLYPHS, cps, 512);

    unsigned char *f = asset("display.ttf", &n);
    face = GetFontDefault();
    if (f) { face = LoadFontFromMemory(".ttf", f, n, 128, cps, cp_count); UnloadFileData(f); }
    if (!IsFontValid(face)) face = GetFontDefault();
    f = asset("ui.ttf", &n);
    small_face = face;
    if (f) { small_face = LoadFontFromMemory(".ttf", f, n, 48, cps, cp_count); UnloadFileData(f); }
    if (!IsFontValid(small_face)) small_face = face;
    SetTextureFilter(face.texture, TEXTURE_FILTER_BILINEAR);
    SetTextureFilter(small_face.texture, TEXTURE_FILTER_BILINEAR);

    const char *files[3] = {"ground.png", "stone.png", "player.png"};
    Texture2D *slots[3] = {&tex_ground, &tex_stone, &tex_player};
    for (int i = 0; i < 3; ++i) {
        *slots[i] = (Texture2D){0};
        f = asset(files[i], &n);
        if (!f) continue;
        Image img = LoadImageFromMemory(".png", f, n);
        if (IsImageValid(img)) { *slots[i] = LoadTextureFromImage(img); UnloadImage(img); }
        UnloadFileData(f);
        if (slots[i]->id) SetTextureFilter(*slots[i], TEXTURE_FILTER_POINT);
    }
    f = asset("icon.png", &n);
    if (f) {
        Image img = LoadImageFromMemory(".png", f, n);
        if (IsImageValid(img)) { SetWindowIcon(img); UnloadImage(img); }
        UnloadFileData(f);
    }
}

static void load_audio(void) {
    if (capture) return;
    const char *names[7] = {"jump.wav", "boost.wav", "land.wav", "coin.wav",
                            "win.wav", "hurt.wav", "checkpoint.wav"};
    if (!IsAudioDeviceReady()) return;
    for (int i = 0; i < 7; ++i) {
        int n = 0;
        unsigned char *f = asset(names[i], &n);
        snd[i] = (Sound){0};
        if (!f) continue;
        Wave w = LoadWaveFromMemory(".wav", f, n);
        if (IsWaveValid(w)) { snd[i] = LoadSoundFromWave(w); SetSoundVolume(snd[i], 0.6f); }
        UnloadWave(w);
        UnloadFileData(f);
    }
}

// ---------------------------------------------------------------------------
// layout: every rectangle the interface uses
// ---------------------------------------------------------------------------

static void layout(void) {
    float b = 86.0f;
    pad_left = (Rectangle){30, VIEW_H - 30 - b, b, b};
    pad_right = (Rectangle){30 + b + 14, VIEW_H - 30 - b, b, b};
    pad_jump = (Rectangle){VIEW_W - 30 - b * 1.12f, VIEW_H - 26 - b * 1.12f, b * 1.12f, b * 1.12f};
    btn_pause = (Rectangle){VIEW_W - 78, 87, 52, 52};

    float cw = 470.0f;
    btn_play = (Rectangle){VIEW_W * 0.5f - cw * 0.5f, 400, cw, 82};
    btn_hint = (Rectangle){VIEW_W * 0.5f - cw * 0.5f, 498, cw, 62};
    card_title = (Rectangle){VIEW_W * 0.5f - 340, 96, 680, 152};
    card_tip = (Rectangle){VIEW_W * 0.5f - 340, 596, 680, 100};

    btn_resume = (Rectangle){VIEW_W * 0.5f - 200, VIEW_H * 0.5f - 66, 400, 62};
    btn_restart = (Rectangle){VIEW_W * 0.5f - 200, VIEW_H * 0.5f + 13, 400, 56};
    btn_home = (Rectangle){VIEW_W * 0.5f - 200, VIEW_H * 0.5f + 88, 400, 52};
    btn_again = (Rectangle){VIEW_W * 0.5f - 200, VIEW_H * 0.5f + 60, 400, 58};
    btn_r_again = (Rectangle){VIEW_W * 0.5f - 140, VIEW_H * 0.5f + 96, 280, 58};
    btn_r_home = (Rectangle){VIEW_W * 0.5f - 140, VIEW_H * 0.5f + 170, 280, 48};
}

static Vector2 pointer(void) { return (Vector2){(GetMouseX() - ox) / U, (GetMouseY() - oy) / U}; }

// ---------------------------------------------------------------------------
// sky: a blue gradient, a soft sun, three parallax hills, drifting clouds
// ---------------------------------------------------------------------------

static void sky(void) {
    d_gradv(0, 0, VIEW_W, 320, sky_top, sky_mid);
    d_gradv(0, 320, VIEW_W, 240, sky_mid, sky_low);
    d_gradv(0, 560, VIEW_W, VIEW_H - 560, sky_low, (Color){226, 246, 255, 255});

    float sx = VIEW_W * 0.80f - cam * 0.02f;
    d_glow(sx, 170, 300.0f, (Color){255, 236, 176, 255});
    d_circle_at((Vector2){sx, 170}, 44, Fade((Color){255, 246, 214, 255}, 0.95f));

    for (int i = 0; i < 13; ++i) {
        float speed = 0.05f + 0.03f * (float)(i % 3);
        float x = fmodf(i * 431.0f + 120.0f - cam * speed + frame * 0.15f, 1800.0f) - 260.0f;
        float y = 70.0f + (float)((i * 53) % 300);
        float w = 170.0f + (float)((i * 37) % 140), h = w * 0.30f;
        Color c = Fade(WHITE, 0.78f);
        d_ellipse((int)x, (int)y, w * 0.5f, h, c);
        d_ellipse((int)(x - w * 0.24f), (int)(y + h * 0.30f), w * 0.28f, h * 0.72f, c);
        d_ellipse((int)(x + w * 0.26f), (int)(y + h * 0.22f), w * 0.30f, h * 0.80f, c);
    }

    const Color tones[3] = {{150, 224, 246, 255}, {108, 200, 228, 255}, {76, 172, 206, 255}};
    for (int layer = 0; layer < 3; ++layer) {
        float k = 0.18f + layer * 0.12f;
        float base = 556.0f + layer * 46.0f;
        float shift = cam * k;
        float step = 260.0f - layer * 40.0f;
        float start = -step * 2.0f - fmodf(shift, step);
        for (float x = start; x < VIEW_W + step; x += step) {
            float wob = sinf((x + shift) * 0.0030f + layer * 1.7f);
            float r = step * (0.70f + 0.22f * wob);
            d_ellipse((int)(x + step * 0.5f), (int)base, (int)r, (int)(r * 0.78f), tones[layer]);
        }
        d_rect(0, (int)base, VIEW_W, VIEW_H - (int)base + 1, tones[layer]);
    }
}

// ---------------------------------------------------------------------------
// world
// ---------------------------------------------------------------------------

static float sx_of(float cm) { return (cm - cam) / 100.0f * PPU; }
static float sy_of(float cm) { return cm / 100.0f * PPU; }

static void draw_tile(int kind, int tx, int ty) {
    float x = sx_of((float)tx * 100.0f);
    if (x < -PPU || x > VIEW_W) return;
    tex_hint = (kind == 3) ? "stone" : "ground";
    Rectangle dst = {floorf(x), (float)ty * PPU, PPU + 1.0f, PPU + 1.0f};
    int col = (tx % 4 + 4) % 4;
    Rectangle src;
    Texture2D tex = tex_ground;
    if (kind == 1) {
        src = (Rectangle){(float)col * 125.0f, 0, 125, 125};
    } else if (kind == 2) {
        int row = 1 + ((tx / 4 + ty) % 3 + 3) % 3;
        src = (Rectangle){(float)col * 125.0f, (float)row * 125.0f, 125, 125};
    } else {
        int row = (ty % 4 + 4) % 4;
        tex = tex_stone;
        src = (Rectangle){(float)col * 125.0f, (float)row * 125.0f, 125, 125};
    }
    d_tex(tex, src.x, src.y, src.width, src.height, dst.x, dst.y, (dst.width < 0 ? -dst.width : dst.width), dst.height);
}

static void draw_coin(float cx, float cy, int phase) {
    float x = sx_of(cx);
    if (x < -40 || x > VIEW_W + 40) return;
    float y = sy_of(cy);
    float spin = sinf((float)frame * 0.10f + (float)phase * 0.06f);
    float rw = PPU * 0.21f * (0.30f + 0.70f * fabsf(spin));
    float rh = PPU * 0.30f;
    d_ellipse((int)x, (int)(y + PPU * 0.42f), (int)(PPU * 0.20f), (int)(PPU * 0.06f), Fade(ink, 0.15f));
    d_ellipse((int)x, (int)y, (int)(rw + 3.0f), (int)(rh + 3.0f), Fade(coral, 0.30f));
    d_ellipse((int)x, (int)y, (int)rw, (int)rh, (Color){255, 198, 74, 255});
    if (rw > PPU * 0.09f)
        d_ellipse((int)(x - rw * 0.28f), (int)(y - rh * 0.30f), (int)(rw * 0.30f), (int)(rh * 0.32f),
                    Fade(cream, 0.85f));
}

static void draw_flag(float xcm, float ground) {
    float x = sx_of(xcm);
    if (x < -100 || x > VIEW_W + 100) return;
    float base = sy_of(ground);
    d_rect((int)(x - 3), (int)(base - PPU * 3.4f), 6, (int)(PPU * 3.4f), ink);
    d_circle_at((Vector2){x, base - PPU * 3.4f}, 6.0f, sun);
    for (int i = 0; i < 4; ++i) {
        float wave = sinf((float)frame * 0.09f + (float)i * 0.8f) * 4.0f;
        d_round(x + 3 + i * 14.0f, base - PPU * 3.3f + wave, 15.0f, 24.0f, 5.0f,
            i % 2 ? mint : Fade(mint, 0.72f));
    }
}

static void draw_hero(void) {
    if (!tex_player.id && !capture) return;
    int f = hero_look / 2;
    if (f < 0) f = 0;
    if (f > 5) f = 5;
    int right = (hero_look % 2) != 0;
    float h = 2.62f * PPU;
    float w = h * (120.0f / 140.0f);
    float x = sx_of(hero_x);
    float feet = sy_of(hero_y);
    if (!capture && (x < -120 || x > VIEW_W + 120)) return;
    d_ellipse((int)x, (int)feet, (int)(w * 0.33f), (int)(w * 0.11f), Fade(ink, 0.20f));
    tex_hint = "player";
    Rectangle src = {(float)f * 120.0f, 0, 120, 140};
    Rectangle dst = {x - w * 0.5f, feet - h, right ? -w : w, h};
    d_tex(tex_player, src.x, src.y, src.width, src.height, dst.x, dst.y, (dst.width < 0 ? -dst.width : dst.width), dst.height);
}

static void spawn(int kind, float xcm, float ycm) {
    int count = kind == 1 ? 8 : 14;
    for (int i = 0; i < count && spark_count < 256; ++i) {
        Spark *s = &sparks[spark_count++];
        s->kind = kind;
        s->x = xcm + (randf((unsigned)(i * 31 + frame)) - 0.5f) * 45.0f;
        s->y = ycm + (randf((unsigned)(i * 17 + 3)) - 0.5f) * 30.0f;
        float a = randf((unsigned)(i * 7 + 5)) * 6.283f;
        float sp = kind == 3 ? 20.0f : (kind == 1 ? 8.0f : 15.0f);
        s->vx = cosf(a) * sp;
        s->vy = sinf(a) * sp - (kind == 1 ? 3.0f : 6.0f);
        s->life = kind == 3 ? 0.55f : 0.42f;
        s->size = (kind == 1 ? 5.0f : 7.0f) * (0.6f + randf((unsigned)(i * 13)));
        s->color = kind == 1 ? WHITE : (kind == 3 ? sun : (Color){255, 198, 74, 255});
    }
}

static void draw_sparks(void) {
    for (int i = 0; i < spark_count; ++i) {
        Spark *s = &sparks[i];
        float k = clampf(s->life / 0.42f, 0.0f, 1.0f);
        d_circle_at((Vector2){sx_of(s->x), sy_of(s->y)}, s->size * (1.5f - 0.5f * k), Fade(s->color, k));
    }
}

static void step_sparks(void) {
    for (int i = 0; i < spark_count; ++i) {
        Spark *s = &sparks[i];
        s->x += s->vx;
        s->y += s->vy;
        s->vy += 1.4f;
        s->life -= 1.0f / 60.0f;
    }
    int w = 0;
    for (int i = 0; i < spark_count; ++i) {
        if (sparks[i].life > 0) sparks[w++] = sparks[i];
    }
    spark_count = w;
}

// ---------------------------------------------------------------------------
// interface
// ---------------------------------------------------------------------------

static void coin_icon(float x, float y, float r) {
    d_ellipse((int)x, (int)y, (int)(r * 0.8f), (int)r, (Color){255, 198, 74, 255});
    d_ellipse((int)x, (int)y, (int)(r * 0.34f), (int)(r * 0.62f), Fade(cream, 0.9f));
}

// ---------------------------------------------------------------------------
// buttons. Same shape everywhere: a soft drop shadow, a body, a darker grey
// bottom edge and a rim. The rim goes black while the button is held, which is
// what makes the press visible.
// ---------------------------------------------------------------------------

static const Color rim_idle = {14, 18, 28, 255};   /* black outline, a touch softer than pure black */
static const Color rim_hot = {0, 0, 0, 255};       /* pure black while the key is held */
static int press_id = -1;   /* which button the finger is on right now */
static int press_t = 0;     /* frames since it went down */
static int release_id = 0;  /* a finished press, waiting to be acted on */
static int ui_blocked = 0;  /* release the finger on the new screen first */

static int ui_pressed(int id, Vector2 m, Rectangle r) {
    (void)m;
    (void)r;
    return press_id == id;
}

static void button(Rectangle r, const char *label, int variant, int id) {
    Vector2 m = (capture) ? (Vector2){-999, -999} : pointer();
    int hot = ui_pressed(id, m, r);
    float sink = hot ? 4.0f : 0.0f;

    // a soft shadow cast by the whole key
    d_round(r.x - 3, r.y + 10, r.width + 6, r.height, r.height * 0.30f, Fade((Color){14, 20, 36, 255}, 0.30f));

    Color body = (variant == 0) ? (Color){86, 214, 172, 255} : (Color){56, 70, 108, 255};
    Color top = (variant == 0) ? (Color){126, 240, 205, 255} : (Color){74, 90, 132, 255};
    if (variant == 2) { body = (Color){70, 62, 40, 255}; top = (Color){96, 86, 58, 255}; }
    Color rim = hot ? rim_hot : rim_idle;

    // the bottom slab: a grey, half-transparent edge that shows how far the cap
    // can travel and makes the button read as a physical key
    d_round(r.x, r.y + 9, r.width, r.height, r.height * 0.30f, (Color){120, 128, 146, 150});
    // the cap itself, which sinks into that edge when held
    d_round(r.x, r.y + sink, r.width, r.height, r.height * 0.30f, body);
    d_round(r.x + 4, r.y + sink + 4, r.width - 8, r.height * 0.44f, r.height * 0.22f, Fade(top, 0.50f));
    d_ring(r.x, r.y + sink, r.width, r.height, r.height * 0.30f, hot ? 5.0f : 4.0f, rim);

    float size = r.height * 0.40f;
    if (size > 32.0f) size = 32.0f;
    Color ink_text = (variant == 0) ? (Color){12, 40, 30, 255} : cream;
    center(label, r.x + r.width * 0.5f, r.y + sink + r.height * 0.5f - size * 0.62f, size, ink_text);
}

static Rectangle ui_rect(int id) {
    switch (id) {
    case 1: return btn_play;
    case 2: return btn_resume;
    case 3: return btn_restart;
    case 4: return btn_home;
    case 5: return btn_r_again;
    case 6: return btn_r_home;
    case 7: return btn_pause;
    default: return (Rectangle){0, 0, 0, 0};
    }
}

// Every screen lays its buttons out over the same screen space, so a button
// that belongs to another screen must never take the press: the menu's big
// "Играть" would otherwise sit on top of the pause card's "В меню".
static int ui_on_screen(int id, int view) {
    if (id == 1) return view == 0;
    if (id == 7) return view == 1;
    if (id == 2 || id == 3 || id == 4) return view == 2;
    if (id == 5 || id == 6) return view == 3;
    return 0;
}

// Which button is under the finger right now, 0 for none.
static int ui_hit(Vector2 m) {
    for (int id = 1; id <= 7; ++id) {
        if (!ui_on_screen(id, view_mode)) continue;
        Rectangle r = ui_rect(id);
        if (r.width > 0 && inside(m, r)) return id;
    }
    return 0;
}

static void draw_hud(void) {
    char buf[96];
    // a soft scrim, so the numbers stay readable against bright clouds
    d_gradv(0, 0, VIEW_W, 168, Fade(ink, 0.30f), Fade(ink, 0.0f));
    Rectangle pill = {26, 88, 148, 50};
    panel(pill, Fade(ink, 0.82f), Fade(sun, 0.50f));
    coin_icon(pill.x + 28, pill.y + 25, 11);
    snprintf(buf, sizeof buf, "%d/%d", n_coins, n_total);
    text(buf, pill.x + 50, pill.y + 11, 24, cream);

    float bw = 300, bx = VIEW_W * 0.5f - bw * 0.5f, by = 64;
    d_round(bx, by, bw, 13, 6.5f, Fade(ink, 0.40f));
    float done = n_total > 0 ? clampf((float)n_coins / (float)n_total, 0.0f, 1.0f) : 0.0f;
    if (done > 0.005f) d_round(bx, by, bw * done, 13, 6.5f, mint);
    d_ring(bx, by, bw, 13, 6.5f, 1.5f, Fade(cream, 0.34f));
    text("ЗЕЛЁНЫЕ ХОЛМЫ", VIEW_W * 0.5f - text_width("ЗЕЛЁНЫЕ ХОЛМЫ", 18) * 0.5f, 34, 18, Fade(cream, 0.98f));

    snprintf(buf, sizeof buf, "%d:%02d", n_seconds / 60, n_seconds % 60);
    float tw = text_width(buf, 22);
    float p2w = tw + 118;
    Rectangle pill2 = {VIEW_W - 26 - 62 - 12 - p2w, 88, p2w, 50};
    panel(pill2, Fade(ink, 0.82f), Fade(lilac, 0.48f));
    text(buf, pill2.x + 16, pill2.y + 12, 22, cream);
    for (int i = 0; i < 3; ++i) {
        Color c = i < n_lives ? coral : Fade(cream, 0.18f);
        float hx = pill2.x + pill2.width - 22 - (float)i * 26, hy = pill2.y + 25;
        d_circle_at((Vector2){hx - 5, hy - 3}, 6.0f, c);
        d_circle_at((Vector2){hx + 5, hy - 3}, 6.0f, c);
        d_tri(hx - 10, hy, hx + 10, hy, hx, hy + 12, c);
    }

    Vector2 pm = (capture) ? (Vector2){-999, -999} : pointer();
    int phot = ui_pressed(7, pm, btn_pause);
    d_round(btn_pause.x, btn_pause.y + 5, btn_pause.width, btn_pause.height, 13.0f, (Color){34, 44, 70, 255});
    d_round(btn_pause.x, btn_pause.y + (phot ? 3.0f : 0.0f), btn_pause.width, btn_pause.height, 13.0f,
            Fade(ink, 0.86f));
    d_ring(btn_pause.x, btn_pause.y + (phot ? 3.0f : 0.0f), btn_pause.width, btn_pause.height, 13.0f,
           phot ? 4.0f : 3.0f, phot ? rim_hot : rim_idle);
    float py2 = btn_pause.y + (phot ? 3.0f : 0.0f);
    d_round(btn_pause.x + 17, py2 + 16, 6, 20, 2.5f, cream);
    d_round(btn_pause.x + 29, py2 + 16, 6, 20, 2.5f, cream);
}

// A pad button: same body, grey edge and black-when-held rim as the menus,
// but a pad is held rather than tapped, so it sinks while the finger is on it.
static void pad(Rectangle r, Color body, Color top, int held) {
    float sink = held ? 4.0f : 0.0f;
    d_round(r.x - 2, r.y + 10, r.width + 4, r.height, r.height * 0.30f, Fade((Color){16, 22, 38, 255}, 0.30f));
    d_round(r.x, r.y + 8, r.width, r.height, r.height * 0.30f, (Color){134, 142, 158, 120});
    d_round(r.x, r.y + sink, r.width, r.height, r.height * 0.30f, body);
    d_round(r.x + 4, r.y + sink + 4, r.width - 8, r.height * 0.44f, r.height * 0.22f, Fade(top, 0.45f));
    d_ring(r.x, r.y + sink, r.width, r.height, r.height * 0.30f, held ? 5.0f : 4.0f,
           held ? rim_hot : rim_idle);
}

static void draw_pads(void) {
    int left = touch_axis < 0 || (axis_state < 0);
    int right = touch_axis > 0 || (axis_state > 0);
    int jumping = jump_down != 0;
    pad(pad_left, (Color){52, 66, 104, 210}, (Color){74, 90, 132, 255}, left);
    pad(pad_right, (Color){52, 66, 104, 210}, (Color){74, 90, 132, 255}, right);
    pad(pad_jump, (Color){56, 150, 126, 220}, (Color){126, 240, 205, 255}, jumping);
    float cy = pad_left.y + pad_left.height * 0.5f - (left ? 4.0f : 0.0f);
    d_tri(pad_left.x + 22, cy, pad_left.x + 48, cy - 15, pad_left.x + 48, cy + 15, cream);
    d_tri(pad_right.x + pad_right.width - 22, cy, pad_right.x + pad_right.width - 48, cy - 15,
          pad_right.x + pad_right.width - 48, cy + 15, cream);
    float jy = pad_jump.y + (jumping ? 4.0f : 0.0f);
    center("▲", pad_jump.x + pad_jump.width * 0.5f, jy + 14, 34, cream);
    center("▲", pad_jump.x + pad_jump.width * 0.5f, jy + 44, 20, Fade(mint, 0.70f));
}

// ---------------------------------------------------------------------------
// the double-jump lesson. It flies in from above the screen, hangs for a few
// seconds, then flies back up and is gone. Purely visual: the game keeps
// running underneath, so the player can try the move while reading it.
// ---------------------------------------------------------------------------

static void draw_tip(int t) {
    float in = clampf((float)t / 26.0f, 0.0f, 1.0f);
    float out = clampf(((float)t - 300.0f) / 46.0f, 0.0f, 1.0f);
    float ease_in = 1.0f - (1.0f - in) * (1.0f - in) * (1.0f - in);
    float ease_out = out * out;
    // starts above the screen and slides down into place, then flies back up
    float rest = 158.0f;
    float y = -150.0f + (rest + 150.0f) * ease_in - 360.0f * ease_out;
    float a = fminf(in * 2.0f, 1.0f) * (1.0f - ease_out);
    if (a <= 0.01f) return;

    float w = 470.0f, h = 108.0f;
    // centred, just under the HUD pills: it is the first thing the eye lands on
    Rectangle r = {VIEW_W * 0.5f - w * 0.5f, 8.0f + y, w, h};

    d_round(r.x - 2, r.y + 10, r.width + 4, r.height, 22.0f, Fade((Color){16, 22, 38, 255}, 0.30f * a));
    d_round(r.x, r.y, r.width, r.height, 22.0f, Fade((Color){22, 30, 54, 255}, 0.94f * a));
    d_round(r.x, r.y + r.height - 16, r.width, 16, 8.0f, Fade((Color){134, 142, 158, 128}, 0.35f * a));
    d_ring(r.x, r.y, r.width, r.height, 22.0f, 4.0f, Fade((Color){0, 0, 0, 255}, a));


    text("Двойной прыжок!", r.x + 22, r.y + 14, 26, Fade(sun, a));
    text("В воздухе нажми прыжок ещё раз —", r.x + 22, r.y + 48, 17, Fade(cream, 0.92f * a));
    text("герой подлетит и рванёт вперёд.", r.x + 22, r.y + 70, 17, Fade(cream, 0.92f * a));
}

static void draw_menu(void) {
    d_rect(0, 0, VIEW_W, VIEW_H, Fade(ink, 0.40f));
    d_gradv(0, 0, VIEW_W, VIEW_H, Fade(ink, 0.05f), Fade(ink, 0.80f));

    Rectangle card = card_title;
    panel(card, Fade(ink, 0.84f), Fade(mint, 0.45f));
    text("Л Е Г Е Н Д А   О   Х О Л М А Х", card.x + 26, card.y + 20, 17, mint);
    text("Clatformer", card.x + 26, card.y + 44, 62, cream);
    char buf[96];
    if (n_best > 0) snprintf(buf, sizeof buf, "Лучший счёт  %d", n_best);
    else snprintf(buf, sizeof buf, "Добеги до флага и не потеряй монеты");
    text(buf, card.x + 28, card.y + card.height - 32, 19, Fade(cream, 0.80f));

    button(btn_play, "Играть", 0, 1);
}

static void draw_pause(void) {
    d_rect(0, 0, VIEW_W, VIEW_H, Fade(ink, 0.62f));
    Rectangle card = {VIEW_W * 0.5f - 260, VIEW_H * 0.5f - 170, 520, 340};
    panel(card, Fade(ink, 0.96f), Fade(lilac, 0.55f));
    center("Пауза", VIEW_W * 0.5f, card.y + 30, 40, cream);
    button(btn_resume, "Продолжить", 0, 2);
    button(btn_restart, "Заново", 1, 3);
    button(btn_home, "В меню", 1, 4);
}

static void draw_result(void) {
    d_rect(0, 0, VIEW_W, VIEW_H, Fade(ink, 0.60f));
    Rectangle card = {VIEW_W * 0.5f - 300, VIEW_H * 0.5f - 238, 600, 476};
    panel(card, Fade(ink, 0.96f), Fade(n_lives > 0 ? mint : coral, 0.70f));
    char buf[96];
    center(n_lives > 0 ? "У Р О В Е Н Ь   П Р О Й Д Е Н" : "Ж И З Н И   К О Н Ч И Л И С Ь",
           VIEW_W * 0.5f, card.y + 26, 18, n_lives > 0 ? mint : coral);
    snprintf(buf, sizeof buf, "%d / %d монет", n_coins, n_total);
    center(buf, VIEW_W * 0.5f, card.y + 58, 26, cream);
    snprintf(buf, sizeof buf, "Время  %d:%02d", n_seconds / 60, n_seconds % 60);
    center(buf, VIEW_W * 0.5f, card.y + 98, 20, Fade(cream, 0.84f));
    snprintf(buf, sizeof buf, "%d", n_score);
    center(buf, VIEW_W * 0.5f, card.y + 134, 46, sun);
    center("счёт", VIEW_W * 0.5f, card.y + 190, 16, Fade(cream, 0.6f));
    if (n_best > 0) {
        snprintf(buf, sizeof buf, "Рекорд  %d", n_best);
        center(buf, VIEW_W * 0.5f, card.y + 216, 17, Fade(cream, 0.62f));
    }
    button(btn_r_again, "Ещё раз", 0, 5);
    button(btn_r_home, "В меню", 1, 6);
}

// ---------------------------------------------------------------------------
// input
// ---------------------------------------------------------------------------

static int key_axis(void) {
    int a = 0;
    if (IsKeyDown(KEY_D) || IsKeyDown(KEY_RIGHT)) a += 1;
    if (IsKeyDown(KEY_A) || IsKeyDown(KEY_LEFT)) a -= 1;
    return a;
}
static int key_jump_down(void) {
    return IsKeyDown(KEY_SPACE) || IsKeyDown(KEY_W) || IsKeyDown(KEY_UP) || IsKeyDown(KEY_Z);
}
static int key_jump_edge(void) {
    return IsKeyPressed(KEY_SPACE) || IsKeyPressed(KEY_W) || IsKeyPressed(KEY_UP) || IsKeyPressed(KEY_Z);
}

static void sample_touch(void) {
    touch_axis = 0;
    touch_jump = 0;
    int n = GetTouchPointCount();
    for (int i = 0; i < n; ++i) {
        Vector2 p = GetTouchPosition(i);
        p.x = (p.x - ox) / U;
        p.y = (p.y - oy) / U;
        if (inside(p, pad_left)) touch_axis -= 1;
        if (inside(p, pad_right)) touch_axis += 1;
        if (inside(p, pad_jump)) touch_jump = 1;
    }
    if (IsMouseButtonDown(MOUSE_BUTTON_LEFT)) {
        Vector2 m = pointer();
        if (inside(m, pad_left)) touch_axis -= 1;
        if (inside(m, pad_right)) touch_axis += 1;
        if (inside(m, pad_jump)) touch_jump = 1;
    }
}

// ---------------------------------------------------------------------------
// scene recorder: instead of a window, write every primitive to a JSON file so
// the layout can be rendered (and checked) on a machine without a GPU
// ---------------------------------------------------------------------------

static void scene_open(const char *path) {
    scene_first = 1;
    scene = fopen(path, "w");
    if (scene) fprintf(scene, "{\"w\":%d,\"h\":%d,\"scale\":%.4f,\"nodes\":[", VIEW_W, VIEW_H, U);
}

static void scene_shot(const char *name) {
    if (!scene) return;
    fprintf(scene, "]}\n");
    fclose(scene);
    scene = NULL;
    (void)name;
}

// ---------------------------------------------------------------------------
// the ABI main.rn talks to
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------

int64_t cl_open(void) {

    const char *m = getenv("CLATFORMER_TEST");
    capture = getenv("CLATFORMER_CAPTURE") != NULL;
    headless = m && strcmp(m, "headless") == 0;
    if (m && strcmp(m, "window") == 0) capture = 1;
    if (headless && getenv("CLATFORMER_CAPTURE")) capture = 1;
    W = VIEW_W;
    H = VIEW_H;
    U = 1.0f;
    if (capture) {
        load_art();
        layout();
        view_mode = 0;
        return 1;
    }
    if (headless) return 1;

#if defined(__ANDROID__)
    InitWindow(960, 540, "Clatformer");
#else
    SetConfigFlags(FLAG_WINDOW_RESIZABLE | FLAG_MSAA_4X_HINT | FLAG_VSYNC_HINT);
    InitWindow(1280, 720, "Clatformer");
    if (IsWindowReady()) SetWindowMinSize(800, 450);
#endif
    if (!IsWindowReady()) return 0;
    SetExitKey(KEY_NULL);
    SetTargetFPS(60);
    load_art();
    InitAudioDevice();
    load_audio();
    layout();
    view_mode = 0;
    return 1;
}

int64_t cl_close(void) {
    if (capture && scene) scene_shot("end");
    if (capture) remove("walk");
    if (capture) return 0;
    if (headless) return 0;
    for (int i = 0; i < 7; ++i) if (snd[i].frameCount) UnloadSound(snd[i]);
    if (tex_ground.id) UnloadTexture(tex_ground);
    if (tex_stone.id) UnloadTexture(tex_stone);
    if (tex_player.id) UnloadTexture(tex_player);
    if (IsAudioDeviceReady()) CloseAudioDevice();
    if (IsWindowReady()) CloseWindow();
    return 0;
}

int64_t cl_bot(void) {
    const char *m = getenv("CLATFORMER_TEST");
    return (m != NULL) ? 1 : 0;
}

int64_t cl_steps(void) { return steps; }
int64_t cl_action(void) { return action; }
int64_t cl_jump(void) { return jump_edge; }
int64_t cl_axis(int64_t axis) {
    if (axis == 0) return axis_state;
    if (axis == 2) return jump_down;
    return 0;
}



int64_t cl_begin(int64_t mode, int64_t coins, int64_t total, int64_t score, int64_t lives) {
    // CLATFORMER_UI_TRACE is for tools/smoke/check_ui.py: it records which
    // screen the game switched to, so a click can be followed end to end
    if (view_mode != (int)mode && getenv("CLATFORMER_UI_TRACE"))
        fprintf(stderr, "screen %lld at frame %d\n", (long long)mode, frame);
    view_mode = (int)mode;
    if (capture && cap_result) view_mode = 3;
    n_coins = (int)coins;
    n_total = (int)total;
    n_score = (int)score;
    n_lives = (int)lives;
    if (headless && !capture) return 0;
    if (!capture) {
        BeginDrawing();
        ClearBackground((Color){8, 14, 28, 255});
    }
    if (!capture) BeginMode2D((Camera2D){{ox, oy}, {0, 0}, 0, U});
    sky();
    return 0;
}

int64_t cl_hud(int64_t best, int64_t seconds) {
    n_best = (int)best;
    n_seconds = (int)seconds;
    return 0;
}


int64_t cl_cam(int64_t cm) {
    cam_target = (float)cm;
    if (capture) cam = cam_override >= 0 ? cam_override : cam_target;

    return 0;
}

int64_t cl_tile(int64_t kind, int64_t tx, int64_t ty) {
    if (headless && !capture) return 0;
    draw_tile((int)kind, (int)tx, (int)ty);
    return 0;
}

int64_t cl_coin(int64_t cx, int64_t cy, int64_t phase, int64_t taken) {
    if ((!headless || capture) && !taken) draw_coin((float)cx, (float)cy, (int)phase);
    return 0;
}

int64_t cl_cloud(int64_t x, int64_t y, int64_t w, int64_t phase) {
    if (!headless) {
        float fx = sx_of(0.0f) + (float)x - (sx_of(0.0f));
        (void)fx;
        float cxx = (float)x - cam;
        if (cxx > -400 && cxx < VIEW_W + 400) {
            float yf = (float)y * 0.9f;
            float wf = (float)w;
            d_ellipse((int)cxx, (int)yf, (int)(wf * 0.5f), (int)(wf * 0.22f), Fade(WHITE, 0.55f));
            d_ellipse((int)(cxx - wf * 0.18f), (int)(yf + wf * 0.07f), (int)(wf * 0.26f),
                        (int)(wf * 0.16f), Fade(WHITE, 0.55f));
            (void)phase;
        }
    }
    return 0;
}

int64_t cl_flag(int64_t x, int64_t ground, int64_t raised) {
    (void)raised;
    if (!headless || capture) draw_flag((float)x, (float)ground);
    return 0;
}

int64_t cl_pose(int64_t x, int64_t y, int64_t vx, int64_t vy, int64_t look, int64_t grounded) {
    hero_vx = (float)vx;
    hero_vy = (float)vy;
    hero_x = (float)x;
    hero_y = (float)y;
    hero_look = (int)look;
    hero_grounded = (int)grounded;
    if (capture || !headless) draw_hero();
    if (getenv("CLATFORMER_TRACE") && frame % 10 == 0)
        fprintf(stderr, "t=%d x=%lld y=%lld vx=%lld vy=%lld g=%lld cam=%.0f\n", frame, (long long)x,
                (long long)y, (long long)vx, (long long)vy, (long long)grounded, cam);
    return 0;
}

static int tip_age = -1;

int64_t cl_tip(int64_t t) {
    tip_age = (int)t;
    return 0;
}

int64_t cl_tip_off(void) {
    tip_age = -1;
    return 0;
}

int64_t cl_effect(int64_t kind, int64_t x, int64_t y) {
    if (!headless || capture) spawn((int)kind, (float)x, (float)y);
    return 0;
}

int64_t cl_flash(void) {
    if (!headless || capture) {
        float x = sx_of(hero_x), y = sy_of(hero_y) - PPU * 1.2f;
        for (int i = 0; i < 3; ++i) {
            float r = PPU * (0.6f + 0.35f * (float)i);
            d_ring_circle(x, y, r, Fade(mint, 0.45f - 0.12f * (float)i));
        }
    }
    return 0;
}

int64_t cl_sound(int64_t id) {
    if (headless) return 0;
    int i = (int)id - 1;
    if (i >= 0 && i < 7 && snd[i].frameCount) PlaySound(snd[i]);
    return 0;
}

int64_t cl_end(void) {
    if (headless && !capture) return 0;
    if (view_mode == 1) {
        draw_sparks();
        draw_hud();
        if (!mobile() && GetTime() < 12.0) { /* the pads are always available */ }
        draw_pads();
    } else if (view_mode == 0) {
        draw_menu();
    } else if (view_mode == 2) {
        draw_sparks();
        draw_pause();
    } else {
        draw_result();
    }
    if (tip_age > 0) draw_tip(tip_age);
    if (capture) {
        if (scene) scene_shot(pending_shot ? pending_shot : "frame");
        return 0;
    }
    if (!capture) {
        EndMode2D();
        EndDrawing();
    }
    return 0;
}

// The bot and the screenshot walkthrough. They only touch input, so the
// physics and rules under test are exactly the ones a player gets.
static int autopilot = -1;

int64_t cl_poll(void) {
    ++frame;
    action = 0;
    jump_edge = 0;
    jump_down = 0;
    axis_state = 0;
    steps = 1;

    if (capture) {
        // one JSON file per interesting frame; the frames in between draw nothing
        pending_shot = shot_name(frame);
        if (pending_shot) {
            if (strcmp(pending_shot, "later") == 0) cam_override = 3000.0f;
            scene_open(pending_shot);
        } else if (!scene) {
            scene_open("walk");  /* a filler frame still has to draw the world */
            pending_shot = NULL;
        }
        // drive the screens through the same input a player would use
        if (frame > 1 && view_mode == 0) action = 1;
        if (frame == 44) action = 2;   // pause
        if (frame == 54) action = 3;   // resume
        if (frame == 660) cap_result = 1;
        return frame <= 665;  /* the walkthrough ends on the result card */
    }

    if (autopilot < 0) {
        const char *m = getenv("CLATFORMER_TEST");
        autopilot = (m && (strcmp(m, "headless") == 0 || strcmp(m, "window") == 0)) ? 1 : 0;
    }

    if (headless) {
        static int finished;
        if (finished) return 0;
        if (view_mode == 3) {
            finished = 1;
            printf("CLATFORMER: done lives=%d coins=%d/%d score=%d seconds=%d x=%.0f\n", n_lives, n_coins,
                   n_total, n_score, n_seconds, hero_x);
            fflush(stdout);
            return 0;
        }
        if (view_mode == 0) { action = 1; return 1; }
        if (frame > 7200) {
            finished = 1;
            printf("CLATFORMER: timeout lives=%d coins=%d score=%d x=%.0f\n", n_lives, n_coins, n_score,
                   hero_x);
            fflush(stdout);
            return 0;
        }
        return 1;
    }

    if (WindowShouldClose()) return 0;
    W = GetScreenWidth();
    H = GetScreenHeight();
    U = fminf((float)W / VIEW_W, (float)H / VIEW_H);
    ox = ((float)W - VIEW_W * U) * 0.5f;
    oy = ((float)H - VIEW_H * U) * 0.5f;
    layout();

    static double acc;
    float dt = clampf(GetFrameTime(), 0.0f, 0.10f);
    acc += dt;
    steps = (int)(acc * 60.0);
    acc -= steps / 60.0;
    if (steps > 4) steps = 4;
    if (steps < 1) steps = 1;
    step_sparks();
    cam += (cam_target - cam) * clampf(dt * 14.0f, 0.0f, 1.0f);
    if (capture) { cam = cam_target; if (cam_override >= 0) cam = cam_override; }
    shake *= 0.88f;

    sample_touch();
    axis_state = key_axis() + touch_axis;
    if (axis_state > 1) axis_state = 1;
    if (axis_state < -1) axis_state = -1;
    jump_down = key_jump_down() || touch_jump;
    jump_edge = key_jump_edge() || (touch_jump && !touch_jump_was);
    touch_jump_was = touch_jump;

    Vector2 m = pointer();

    // One button at a time. A press belongs to the button it started on, so
    // dragging off it cancels, and every press is released before the action
    // fires: a tap can never be read twice, and the next screen never starts
    // with a finger still "down" on the button that opened it.
    int down = IsMouseButtonDown(MOUSE_BUTTON_LEFT) || GetTouchPointCount() > 0;
    int hit = down ? ui_hit(m) : 0;
    if (hit != 0 && press_id == -1 && !ui_blocked) {
        press_id = hit;
        press_t = 0;
    }
    if (!down) {
        if (press_id != -1 && press_t > 0) release_id = press_id;
        press_id = -1;
    }
    if (press_id != -1) ++press_t;

    // the previous finger-up was the end of the press that opened this screen
    if (ui_blocked && !down) ui_blocked = 0;

    if (release_id != 0) {
        int r = release_id;
        release_id = 0;
        ui_blocked = 1;
        if (!ui_on_screen(r, view_mode)) r = 0;
        if (view_mode == 0 && r == 1) action = 1;
        else if (view_mode == 1 && r == 7) action = 2;
        else if (view_mode == 2 && r == 2) action = 3;
        else if (view_mode == 2 && r == 3) action = 1;
        else if (view_mode == 2 && r == 4) action = 4;
        else if (view_mode == 3 && r == 5) action = 5;
        else if (view_mode == 3 && r == 6) action = 4;
    }

    if (view_mode == 0) {
        if (IsKeyPressed(KEY_ENTER) || IsKeyPressed(KEY_ONE) || IsKeyPressed(KEY_SPACE)) action = 1;
        if (IsKeyPressed(KEY_ESCAPE)) return 0;
    } else if (view_mode == 1) {
        if (IsKeyPressed(KEY_ESCAPE) || IsKeyPressed(KEY_P)) action = 2;
        if (IsKeyPressed(KEY_R)) action = 1;
    } else if (view_mode == 2) {
        if (IsKeyPressed(KEY_ESCAPE) || IsKeyPressed(KEY_P) || IsKeyPressed(KEY_ENTER)) action = 3;
        jump_edge = 0;
    } else {
        if (IsKeyPressed(KEY_ENTER)) action = 5;
        if (IsKeyPressed(KEY_ESCAPE)) action = 4;
        jump_edge = 0;
    }
    (void)press_t;
    (void)hero_vy;
    (void)hero_grounded;
    (void)hero_vx;
    (void)btn_hint;
    (void)shake;

    if (autopilot) {
        if (view_mode == 0) action = 1;
        else if (view_mode == 3) {
            if (frame >= 900) return 0;
        }
        axis_state = 0;
        if (getenv("CLATFORMER_CAPTURE")) {
            if (frame == 30) TakeScreenshot("01-menu.png");
            if (frame == 120) TakeScreenshot("02-play.png");
            if (frame == 300) TakeScreenshot("03-jump.png");
            if (frame == 620) TakeScreenshot("04-later.png");
            if (view_mode == 3) {
                TakeScreenshot("05-result.png");
                printf("CLATFORMER: done lives=%d coins=%d/%d score=%d seconds=%d x=%.0f\n", n_lives,
                       n_coins, n_total, n_score, n_seconds, hero_x);
                fflush(stdout);
                return 0;
            }
            if (frame > 1400) return 0;
        }
    }
    return 1;
}
