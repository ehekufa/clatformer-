#!/usr/bin/env bash
# Build the desktop game and lay out a runnable directory:
#   <release>/game   the binary, its assets and a README
#   <release>/sdk    the standalone Ran SDK that built it
# Requires: SINGULARITY_SDK (or a ./singularity in the sandbox), raylib sources,
# and RAYLIB_DIR pointing at an installed raylib (include/ + lib/).
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
if [[ $# != 1 ]]; then printf 'Usage: %s <new-release-directory>\n' "$0" >&2; exit 2; fi

sdk=${SINGULARITY_SDK:-$root/sdk}
[[ -x $sdk/bin/singularity ]] || { printf 'Set SINGULARITY_SDK to an installed Ran SDK\n' >&2; exit 2; }
raylib=${RAYLIB_DIR:-}
[[ -f $raylib/include/raylib.h ]] || { printf 'Set RAYLIB_DIR to an installed raylib\n' >&2; exit 2; }

exe=clatformer
platform_link=()
case $(uname -s) in
    Linux)
        # a static raylib still needs the system libraries it drives
        platform_link=(--link-lib m --link-lib pthread --link-lib dl --link-lib rt
                       --link-lib X11 --link-arg -Wl,-rpath,'$ORIGIN')
        ;;
    MSYS*|MINGW*|CYGWIN*)
        exe+=.exe
        platform_link=(--link-lib opengl32 --link-lib gdi32 --link-lib winmm --link-arg -static)
        ;;
    *) printf 'Supported desktop hosts: Linux and Windows (MinGW)\n' >&2; exit 2 ;;
esac

release=$1
[[ ! -e $release ]] || { printf 'Destination already exists: %s\n' "$release" >&2; exit 2; }
mkdir -p "$release/game"
cp -R -- "$sdk" "$release/sdk"

"$sdk/bin/singularity" check "$root/game/main.rn"
"$sdk/bin/singularity" build "$root/game/main.rn" \
    --c-source "$root/game/present.c" \
    --c-include "$raylib/include" \
    --link-search "$raylib/lib" --link-lib raylib \
    ${platform_link[@]+"${platform_link[@]}"} -o "$release/game/$exe"

strip "$release/game/$exe" 2>/dev/null || true
cp -- "$root/assets/img/"* "$release/game/"
cp -- "$root/assets/fonts/"* "$release/game/"
cp -- "$root/assets/sfx/"* "$release/game/"
cp -- "$root/docs/README-game.md" "$release/game/README.md"
cp -- "$root/LICENSE" "$release/game/LICENSE.txt"

CLATFORMER_TEST=headless "$release/game/$exe"
printf 'Clatformer desktop: %s\n' "$release"
