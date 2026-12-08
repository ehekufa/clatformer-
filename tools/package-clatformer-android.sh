#!/usr/bin/env bash
# Compile the same Ran game for arm64 phones and x86-64 emulators and wrap it
# in a signed debug APK. Requires ANDROID_HOME (or ANDROID_SDK_ROOT), the
# 27.2.12479018 NDK, build-tools 35.0.0, gradle, and SINGULARITY_SDK.
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
if [[ $# != 1 ]]; then printf 'Usage: %s <output.apk>\n' "$0" >&2; exit 2; fi

sdk=${SINGULARITY_SDK:-$root/sdk}
[[ -x $sdk/bin/singularity ]] || { printf 'Set SINGULARITY_SDK to an installed Ran SDK\n' >&2; exit 2; }
android_sdk=${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}
[[ -n $android_sdk ]] || { printf 'Set ANDROID_HOME or ANDROID_SDK_ROOT\n' >&2; exit 2; }
ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-$android_sdk/ndk/27.2.12479018}}
toolchain=$ndk/build/cmake/android.toolchain.cmake
[[ -f $toolchain ]] || { printf 'Android NDK toolchain not found: %s\n' "$toolchain" >&2; exit 2; }
build_tools=$android_sdk/build-tools/35.0.0

output=$1
[[ $output == *.apk ]] || { printf 'Expected an .apk output path\n' >&2; exit 2; }

work=$(mktemp -d "${TMPDIR:-/tmp}/clatformer-android.XXXXXX")
trap 'rm -rf -- "$work"' EXIT

raylib=${RAYLIB_SOURCE:-}
if [[ -z $raylib ]]; then
    curl -fsSL "https://codeload.github.com/raysan5/raylib/tar.gz/refs/tags/5.5" -o "$work/raylib.tar.gz"
    mkdir -p "$work/raylib"
    tar -xzf "$work/raylib.tar.gz" -C "$work/raylib" --strip-components=1
    raylib=$work/raylib
fi

mkdir -p "$work/assets"
"$sdk/bin/singularity" emit-c "$root/game/main.rn" -o "$work/generated.c"
cp -- "$root/assets/img/"* "$work/assets/"
cp -- "$root/assets/fonts/"* "$work/assets/"
cp -- "$root/assets/sfx/"* "$work/assets/"

for abi in arm64-v8a x86_64; do
    cmake -S "$root/android" -B "$work/$abi" \
        -DCMAKE_TOOLCHAIN_FILE="$toolchain" -DANDROID_ABI="$abi" -DANDROID_PLATFORM=23 \
        -DCMAKE_BUILD_TYPE=MinSizeRel -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
        -DRAYLIB_SOURCE="$raylib" \
        -DCLATFORMER_GENERATED_C="$work/generated.c" \
        -DCLATFORMER_RUNTIME="$sdk/lib/singularity/runtime"
    cmake --build "$work/$abi" --parallel
    mkdir -p "$work/libs/$abi"
    cp -- "$work/$abi/libclatformer.so" "$work/libs/$abi/"
done

"${GRADLE:-gradle}" -p "$root" --no-daemon --console=plain \
    "-PclatformerBuildDir=$work/build" "-PclatformerLibs=$work/libs" "-PclatformerAssets=$work/assets" \
    :clatformer-android:assembleDebug

apk=$work/build/outputs/apk/debug/clatformer-android-debug.apk
[[ -s $apk ]] || { printf 'Gradle did not produce %s\n' "$apk" >&2; find "$work/build/outputs" -name '*.apk' >&2; exit 1; }
"$build_tools/apksigner" verify "$apk"
"$build_tools/zipalign" -c -P 16 4 "$apk" || { printf 'APK ZIP alignment verification failed\n' >&2; exit 1; }
cp -f -- "$apk" "$output"
printf 'Clatformer Android: %s bytes\n%s\n' "$(wc -c < "$output")" "$output"
