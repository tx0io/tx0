//! Repository tasks that do not fit into the compiler or clippy.
//!
//! `cargo xtask policy` verifies that
//!
//! - every crate from outside the repository is listed in `dependencies.toml`, and every
//!   listed crate is still used,
//! - every workspace crate inherits the workspace lints and has a description.
//!
//! `cargo xtask bench <dir>...` measures `tx0 status` on real trees and checks the
//! latency budgets.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod bench;

fn main() -> ExitCode {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lives in the workspace").to_owned();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((command, [])) if command == "policy" => report(&policy(&root)),
        Some((command, dirs)) if command == "bench" && !dirs.is_empty() => report(&bench::run(&root, dirs)),
        _ => {
            eprintln!("usage: cargo xtask policy | cargo xtask bench <dir>...");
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
    problems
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
