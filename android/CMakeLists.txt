cmake_minimum_required(VERSION 3.12)
project(clatformer LANGUAGES C)

if(NOT ANDROID OR NOT DEFINED CLATFORMER_GENERATED_C OR NOT DEFINED CLATFORMER_RUNTIME)
    message(FATAL_ERROR "Use tools/package-clatformer-android.sh to build the Android game")
endif()

# The raylib checkout is downloaded by the packaging script.
if(NOT DEFINED RAYLIB_SOURCE)
    message(FATAL_ERROR "Set RAYLIB_SOURCE to a raylib source tree")
endif()

set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(PLATFORM Android CACHE STRING "" FORCE)
set(BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
add_subdirectory("${RAYLIB_SOURCE}" raylib)

add_library(clatformer SHARED "${CLATFORMER_GENERATED_C}" "${CLATFORMER_RUNTIME}/ran_runtime.c" ../game/present.c)
target_include_directories(clatformer PRIVATE "${CLATFORMER_RUNTIME}")
set_target_properties(clatformer PROPERTIES C_STANDARD 11 C_STANDARD_REQUIRED YES C_EXTENSIONS NO)
target_compile_options(clatformer PRIVATE -ffp-contract=off)
# Pull the NativeActivity entry point (and its android_main) from static raylib.
# 16 KiB mapping support is required on newer Android devices.
target_link_options(clatformer PRIVATE -Wl,--undefined=ANativeActivity_onCreate -Wl,-z,max-page-size=16384 -Wl,--no-undefined -Wl,--strip-debug)
target_link_libraries(clatformer PRIVATE raylib dl)
