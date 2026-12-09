// A GPU-less stand-in for raylib.
//
// The game can be played headlessly (CLATFORMER_TEST=headless), but that path
// skips real input: it drives the bot instead of the buttons. A whole class of
// bugs lives only in the windowed path -- a click on "Играть", the pause card,
// a button that swallows a press -- and none of it can be reached on a machine
// with no display. This file implements just the raylib API game/present.c
// calls, so the game can be linked against it, run, and clicked through in CI.
//
// The click script comes from STUB_CLICKS as a list of
// "frame:x:y" entries: the mouse goes down on that point for six frames and
// comes back up, which is exactly what a tap looks like to the game.
#include "raylib.h"
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int frame_no;
static int mouse_down;
static int mx = 640, my = 440;
static long rounded_calls;

static void note(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    va_end(ap);
}

static void click_step(void) {
    const char *plan = getenv("STUB_CLICKS");
    if (!plan) {
        if (frame_no == 20) { mouse_down = 1; note("stub: press 640,440\n"); }
        if (frame_no == 26) { mouse_down = 0; note("stub: release\n"); }
        return;
    }
    // "200:640:440;300:1228:113" -- one entry per tap
    const char *p = plan;
    while (*p) {
        int f = 0, x = 0, y = 0;
        if (sscanf(p, "%d:%d:%d", &f, &x, &y) == 3) {
            if (frame_no == f) {
                mouse_down = 1; mx = x; my = y;
                note("stub: press %d,%d\n", x, y);
            } else if (frame_no == f + 6) {
                mouse_down = 0;
                note("stub: release\n");
            }
        }
        p = strchr(p, ';');
        if (!p) break;
        ++p;
    }
}

void InitWindow(int w, int h, const char *t) { note("stub: window %dx%d %s\n", w, h, t); }
bool IsWindowReady(void) { return true; }
bool WindowShouldClose(void) { return frame_no > 900; }
void CloseWindow(void) {}
void SetExitKey(int k) { (void)k; }
void SetTargetFPS(int f) { (void)f; }
void SetConfigFlags(unsigned f) { (void)f; }
void SetWindowMinSize(int w, int h) { (void)w; (void)h; }
void SetWindowIcon(Image i) { (void)i; }
int GetScreenWidth(void) { return 1280; }
int GetScreenHeight(void) { return 720; }
float GetFrameTime(void) { return 1.0f / 60.0f; }
double GetTime(void) { return frame_no / 60.0; }

void BeginDrawing(void) {}
void EndDrawing(void) {
    ++frame_no;
    click_step();
}
void ClearBackground(Color c) { (void)c; }
void BeginMode2D(Camera2D c) { (void)c; }
void EndMode2D(void) {}

bool IsMouseButtonDown(int b) { (void)b; return mouse_down; }
int GetMouseX(void) { return mx; }
int GetMouseY(void) { return my; }
int GetTouchPointCount(void) { return 0; }
Vector2 GetTouchPosition(int i) { (void)i; return (Vector2){0, 0}; }
bool IsKeyDown(int k) { (void)k; return false; }
bool IsKeyPressed(int k) { (void)k; return false; }

// A button that suddenly draws millions of rounded boxes is a loop, not a
// picture: shout about it instead of letting CI hang until the job timeout.
void DrawRectangleRounded(Rectangle r, float round, int seg, Color c) {
    (void)r; (void)round; (void)seg; (void)c;
    if (++rounded_calls == 2000000) note("stub: 2M rounded rectangles, something is looping\n");
    if (rounded_calls > 4000000) {
        note("stub: too much drawing, aborting\n");
        exit(3);
    }
}
void DrawRectangleRoundedLinesEx(Rectangle r, float round, int seg, float th, Color c) {
    (void)r; (void)round; (void)seg; (void)th; (void)c;
}
void DrawRectangleRec(Rectangle r, Color c) { (void)r; (void)c; }
void DrawRectangleLinesEx(Rectangle r, float t, Color c) { (void)r; (void)t; (void)c; }
void DrawRectangleGradientV(int x, int y, int w, int h, Color a, Color b) { (void)x;(void)y;(void)w;(void)h;(void)a;(void)b; }
void DrawEllipse(int x, int y, float rx, float ry, Color c) { (void)x;(void)y;(void)rx;(void)ry;(void)c; }
void DrawCircleGradient(int x, int y, float r, Color a, Color b) { (void)x;(void)y;(void)r;(void)a;(void)b; }
void DrawCircleLines(int x, int y, float r, Color c) { (void)x;(void)y;(void)r;(void)c; }
void DrawTriangle(Vector2 a, Vector2 b, Vector2 c, Color col) { (void)a;(void)b;(void)c;(void)col; }
void DrawTriangleLines(Vector2 a, Vector2 b, Vector2 c, Color col) { (void)a;(void)b;(void)c;(void)col; }
void DrawTriangleFan(const Vector2 *p, int n, Color c) { (void)p;(void)n;(void)c; }
void DrawTriangleStrip(const Vector2 *p, int n, Color c) { (void)p;(void)n;(void)c; }
void DrawTextEx(Font f, const char *t, Vector2 p, float size, float sp, Color c) {
    (void)f; (void)t; (void)p; (void)size; (void)sp; (void)c;
}
Vector2 MeasureTextEx(Font f, const char *t, float size, float sp) {
    (void)f; (void)sp;
    return (Vector2){(float)strlen(t) * size * 0.52f, size};
}
void DrawTexturePro(Texture2D t, Rectangle s, Rectangle d, Vector2 o, float rot, Color c) {
    (void)t; (void)s; (void)d; (void)o; (void)rot; (void)c;
}
Color Fade(Color c, float a) { c.a = (unsigned char)((float)c.a * a); return c; }
bool CheckCollisionPointRec(Vector2 p, Rectangle r) {
    return (p.x >= r.x) && (p.x <= r.x + r.width) && (p.y >= r.y) && (p.y <= r.y + r.height);
}

Font GetFontDefault(void) { Font f = {0}; f.baseSize = 10; return f; }
bool IsFontValid(Font f) { return f.baseSize > 0; }
Font LoadFontFromMemory(const char *t, const unsigned char *d, int n, int size, int *cps, int cn) {
    (void)t; (void)d; (void)n; (void)cps; (void)cn;
    Font f = {0};
    f.baseSize = size;
    f.glyphCount = 1;
    f.glyphs = calloc(1, sizeof(GlyphInfo));
    f.recs = calloc(1, sizeof(Rectangle));
    f.texture.id = 1;
    return f;
}
const char *GetApplicationDirectory(void) { return "./"; }
unsigned char *LoadFileData(const char *p, int *n) {
    FILE *f = fopen(p, "rb");
    if (!f) { *n = 0; return NULL; }     // no assets is fine: they are only pictures
    fseek(f, 0, SEEK_END);
    long sz = ftell(f);
    fseek(f, 0, SEEK_SET);
    unsigned char *b = malloc(sz > 0 ? (size_t)sz : 1);
    if (!b || fread(b, 1, (size_t)sz, f) != (size_t)sz) { fclose(f); free(b); *n = 0; return NULL; }
    fclose(f);
    *n = (int)sz;
    return b;
}
void UnloadFileData(unsigned char *d) { free(d); }
Image LoadImageFromMemory(const char *t, const unsigned char *d, int n) {
    (void)t; (void)d; (void)n;
    Image i = {0};
    i.width = 4; i.height = 4; i.format = 7; i.data = malloc(64);
    return i;
}
bool IsImageValid(Image i) { return i.data != NULL; }
void UnloadImage(Image i) { free(i.data); }
Texture2D LoadTextureFromImage(Image i) {
    (void)i;
    Texture2D t = {0};
    t.id = 2; t.width = 64; t.height = 64;
    return t;
}
void UnloadTexture(Texture2D t) { (void)t; }
void SetTextureFilter(Texture2D t, int f) { (void)t; (void)f; }
void InitAudioDevice(void) {}
bool IsAudioDeviceReady(void) { return true; }
void CloseAudioDevice(void) {}
Wave LoadWaveFromMemory(const char *t, const unsigned char *d, int n) {
    (void)t; (void)d; (void)n;
    Wave w = {0};
    w.frameCount = 100; w.sampleRate = 44100; w.sampleSize = 16; w.channels = 1;
    return w;
}
bool IsWaveValid(Wave w) { return w.frameCount > 0; }
void UnloadWave(Wave w) { (void)w; }
Sound LoadSoundFromWave(Wave w) { (void)w; Sound s = {0}; s.frameCount = 100; return s; }
void UnloadSound(Sound s) { (void)s; }
void PlaySound(Sound s) { (void)s; }
void SetSoundVolume(Sound s, float v) { (void)s; (void)v; }
void TakeScreenshot(const char *p) { (void)p; }
void TraceLog(int level, const char *fmt, ...) { (void)level; (void)fmt; }
