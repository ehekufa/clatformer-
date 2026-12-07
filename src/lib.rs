//! Android entry point.
//!
//! `cargo quad-apk` compiles this crate as a `cdylib`, appends miniquad's JNI
//! glue (taken from `miniquad/src/native/android/mod_inject.rs`) to this file
//! and generates the Java activity that loads the library. The glue expects the
//! game crate to expose `main()`, so the whole game module tree is re-exported
//! from the binary target and started through `macroquad::main` there.
//!
//! Nothing in here is compiled for desktop or wasm builds: `android` is a
//! non-default feature, so plain `cargo build` only ever sees `src/main.rs`.

#[path = "main.rs"]
mod game_main;

pub use game_main::*;
