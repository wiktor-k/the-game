//! Notes which version of the language's sources the server is built from,
//! in `SOURCES`, see `src/sources.rs`.

#[path = "src/sources.rs"]
mod sources;

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let version = sources::version(&root).expect("the sources it's built from");
    println!("cargo:rustc-env=SOURCES={version}");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=../script/src");
}
