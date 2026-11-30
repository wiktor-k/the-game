//! Puts `memory.x` on the linker search path, with 4 MiB of flash for the
//! `flash-4m` feature, and selects the cortex-m-rt linker script.

use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut memory = include_str!("memory.x").to_owned();
    if env::var_os("CARGO_FEATURE_FLASH_4M").is_some() {
        memory = memory.replace("16384K", "4096K");
    }
    fs::write(out.join("memory.x"), memory).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=memory.x");

    println!("cargo:rustc-link-arg-bins=--nmagic");
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
}
