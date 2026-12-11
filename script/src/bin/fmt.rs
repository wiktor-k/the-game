//! Formats scripts: `.lisp` files, and those in `.tmx` maps.
//!
//! `fmt [--check] [path…]`: the files given, and those in the folders
//! given (`game` without any), rewritten; with `--check` only listed,
//! failing if any needs it. `fmt -` formats standard input to standard
//! output, for an editor.

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["-"] {
        let mut src = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut src) {
            eprintln!("stdin: {e}");
            return ExitCode::FAILURE;
        }
        let _ = std::io::stdout().write_all(format_lisp(&src).as_bytes());
        return ExitCode::SUCCESS;
    }
    let check = args.iter().any(|a| a == "--check");
    args.retain(|a| a != "--check");
    if args.is_empty() {
        args.push("game".into());
    }
    let mut files = Vec::new();
    for arg in &args {
        if let Err(e) = collect(Path::new(arg), &mut files) {
            eprintln!("{arg}: {e}");
            return ExitCode::FAILURE;
        }
    }
    let mut unformatted = false;
    for file in files {
        let result = std::fs::read_to_string(&file).and_then(|src| {
            let formatted = match file.extension().and_then(|e| e.to_str()) {
                Some("tmx") => script::format_tmx(&src),
                _ => format_lisp(&src),
            };
            if formatted == src {
                return Ok(());
            }
            unformatted = true;
            println!("{}", file.display());
            if check {
                return Ok(());
            }
            std::fs::write(&file, formatted)
        });
        if let Err(e) = result {
            eprintln!("{}: {e}", file.display());
            return ExitCode::FAILURE;
        }
    }
    if check && unformatted {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// A `.lisp` file, formatted, ending in a newline.
fn format_lisp(src: &str) -> String {
    let mut formatted = script::format(src);
    if !formatted.ends_with('\n') {
        formatted.push('\n');
    }
    formatted
}

/// `path` if it's a script, or the scripts under it.
fn collect(path: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if !path.is_dir() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(path)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for entry in entries {
        let script = matches!(
            entry.extension().and_then(|e| e.to_str()),
            Some("lisp" | "tmx")
        );
        if entry.is_dir() || script {
            collect(&entry, files)?;
        }
    }
    Ok(())
}
