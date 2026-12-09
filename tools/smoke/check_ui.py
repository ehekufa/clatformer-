#!/usr/bin/env python3
"""Click the game through every screen, with no GPU and no window.

`tools/smoke/fake_raylib.c` replaces raylib, so the real windowed code path
(the one a player uses) runs on a headless runner. This script builds that
binary, points the fake mouse at each button in turn and checks that every
screen appears where the tap says it should.

    SINGULARITY_SDK=/path/sdk RAYLIB_INCLUDE=/path/include python3 tools/smoke/check_ui.py

The coordinates are the ones layout() in game/present.c hands those buttons.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# the middle of each button, straight from layout() in present.c
PLAY = (640, 440)
PAUSE = (1228, 113)
RESUME = (640, 325)
RESTART = (640, 405)
HOME = (640, 474)

# frame, tap, screen we must be on afterwards (0 menu, 1 play, 2 pause, 3 result)
SCRIPT = [
    (20, PLAY, 1),      # menu -> play
    (100, PAUSE, 2),    # HUD -> pause
    (130, RESUME, 1),   # pause -> play
    (200, PAUSE, 2),
    (230, HOME, 0),     # pause -> menu
    (300, PLAY, 1),
    (400, PAUSE, 2),
    (430, RESTART, 1),  # pause -> play again
]


def main() -> int:
    sdk = os.environ.get("SINGULARITY_SDK", "")
    if not sdk:
        print("set SINGULARITY_SDK to an installed Ran SDK", file=sys.stderr)
        return 2
    inc = os.environ.get("RAYLIB_INCLUDE", "")
    if not inc:
        print("set RAYLIB_INCLUDE to a directory with raylib.h", file=sys.stderr)
        return 2

    work = tempfile.mkdtemp(prefix="clatformer-ui-")
    fake = os.path.join(work, "fake_raylib.o")
    subprocess.run(["gcc", "-std=c11", "-O1", "-c",
                    os.path.join(ROOT, "tools", "smoke", "fake_raylib.c"),
                    "-I", inc, "-o", fake], check=True)

    exe = os.path.join(work, "clatformer-ui")
    subprocess.run([os.path.join(sdk, "bin", "singularity"), "build",
                    os.path.join(ROOT, "game", "main.rn"),
                    "--c-source", os.path.join(ROOT, "game", "present.c"),
                    "--c-include", inc,
                    "--link-arg", fake, "-o", exe], check=True)

    clicks = ";".join(f"{frame}:{p[0]}:{p[1]}" for frame, p, _ in SCRIPT)
    env = dict(os.environ)
    env["STUB_CLICKS"] = clicks
    env["CLATFORMER_UI_TRACE"] = "1"   # present.c prints "screen N at frame M"
    env.pop("CLATFORMER_TEST", None)    # real input, not the bot
    env.pop("CLATFORMER_CAPTURE", None)
    try:
        run = subprocess.run([exe], cwd=work, env=env, capture_output=True,
                             text=True, timeout=180)
    except subprocess.TimeoutExpired:
        print("the game froze: not a single frame finished in 180 s", file=sys.stderr)
        return 1
    finally:
        shutil.rmtree(work, ignore_errors=True)
    log = run.stderr + run.stdout

    screens = [(int(m.group(2)), int(m.group(1)))
               for m in re.finditer(r"^screen (\d+) at frame (\d+)", log, re.M)]
    print(log.strip())
    print("screens:", screens)

    failed = 0
    for frame, _, want in SCRIPT:
        after = [s for f, s in screens if frame <= f < frame + 60]
        if not after:
            print(f"tap at frame {frame} did nothing", file=sys.stderr)
            failed += 1
        elif after[0] != want:
            print(f"tap at frame {frame}: went to screen {after[0]}, expected {want}", file=sys.stderr)
            failed += 1
    if "looping" in log:
        print("a draw loop was detected", file=sys.stderr)
        failed += 1
    if run.returncode != 0:
        print(f"the game exited with {run.returncode}", file=sys.stderr)
        failed += 1
    if failed:
        return 1
    print("ui: every button went to the right screen")
    return 0


if __name__ == "__main__":
    sys.exit(main())
