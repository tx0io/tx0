//! Repository tasks that do not fit into the compiler or clippy.
//!
//! `cargo xtask policy` verifies that
//!
//! - every crate from outside the repository is listed in `dependencies.toml`, and every
//!   listed crate is still used,
//! - every workspace crate inherits the workspace lints and has a description,
//! - only `crates/sys` allows `unsafe` code.
//!
//! `cargo xtask docs [--check]` writes `docs/rules.md` from the rule catalog, or checks that
//! it is current.
//!
//! `cargo xtask bench <dir>...` measures `tx0 status` on real trees and checks the
//! latency budgets.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod bench;
mod docs;

fn main() -> ExitCode {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lives in the workspace").to_owned();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((command, [])) if command == "policy" => report(&policy(&root)),
        Some((command, dirs)) if command == "bench" && !dirs.is_empty() => report(&bench::run(&root, dirs)),
        Some((command, rest)) if command == "docs" => report(&docs::run(&root, rest == ["--check"])),
        _ => {
            eprintln!("usage: cargo xtask policy | cargo xtask docs [--check] | cargo xtask bench <dir>...");
            ExitCode::FAILURE
        }
    }
}

fn report(problems: &[String]) -> ExitCode {
    if problems.is_empty() {
        return ExitCode::SUCCESS;
    }
    for problem in problems {
        eprintln!("policy: {problem}");
    }
    ExitCode::FAILURE
}

fn policy(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let lock = read(&root.join("Cargo.lock"));
    let allowed = sections(&read(&root.join("dependencies.toml")));
    let external = external_packages(&lock);
    for name in external.difference(&allowed) {
        problems.push(format!("`{name}` is not listed in dependencies.toml"));
    }
    for name in allowed.difference(&external) {
        problems.push(format!("`{name}` is listed in dependencies.toml but no longer used"));
    }
    for manifest in crate_manifests(root) {
        let text = read(&manifest);
        let shown = manifest.strip_prefix(root).unwrap_or(&manifest).display();
        if !text.contains("[lints]\nworkspace = true") {
            problems.push(format!("{shown} does not inherit the workspace lints"));
        }
        if !text.lines().any(|line| line.starts_with("description = ")) {
            problems.push(format!("{shown} has no description"));
        }
    }
    for file in rust_files(root) {
        let shown = file.strip_prefix(root).unwrap_or(&file).display().to_string();
        if read(&file).contains(concat!("allow(", "unsafe_code)")) && !shown.starts_with(UNSAFE_CRATE) {
            problems.push(format!("{shown} allows unsafe code, which only {UNSAFE_CRATE} may"));
        }
    }
    problems
}

/// The one crate that may contain `unsafe` code: the calls into the operating system.
const UNSAFE_CRATE: &str = "crates/sys/";

/// Every `.rs` file of the workspace, outside build output.
fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending = vec![root.join("crates"), root.join("xtask")];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// Names of `[section]` headers.
fn sections(toml: &str) -> BTreeSet<String> {
    toml.lines().filter_map(|line| line.strip_prefix('[')?.strip_suffix(']')).map(str::to_owned).collect()
}

/// Packages in the lock file that come from a registry or git, not from this repository.
fn external_packages(lock: &str) -> BTreeSet<String> {
    lock.split("[[package]]")
        .filter(|block| block.contains("\nsource = "))
        .filter_map(|block| {
            let line = block.lines().find(|line| line.starts_with("name = "))?;
            Some(line.trim_start_matches("name = ").trim_matches('"').to_owned())
        })
        .collect()
}

fn crate_manifests(root: &Path) -> Vec<PathBuf> {
    let mut manifests = vec![root.join("xtask/Cargo.toml")];
    if let Ok(entries) = fs::read_dir(root.join("crates")) {
        let mut crates: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path().join("Cargo.toml"))
            .filter(|p| p.exists())
            .collect();
        crates.sort();
        manifests.extend(crates);
    }
    manifests
}
