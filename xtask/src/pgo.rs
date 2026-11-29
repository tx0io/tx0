//! A profile-guided build of `tx0`.
//!
//! `cargo xtask pgo [--target TRIPLE] [--train DIR]...` builds an instrumented `tx0` with the
//! `dist` profile, runs it on the source samples in this repository (the parser snapshot
//! inputs of every language) and on any further `--train` trees, merges the profiles with
//! `llvm-profdata` from the `llvm-tools` rustup component, and builds `tx0` again with them.
//! The result is `target/pgo/<triple>/dist/tx0`.
//!
//! Each training tree is checked twice with all rules: once with an empty cache, so parsing
//! and the rules are measured, and once more with the warm cache, the common case in editors
//! and hooks. Both builds use their own target directory, so they do not invalidate the
//! ordinary one.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

/// The trees in this repository used for training: inputs of the parser snapshot tests.
const SAMPLES: &[&str] = &[
    "crates/lang-c/tests/snapshots",
    "crates/lang-go/tests/snapshots",
    "crates/lang-java/tests/snapshots",
    "crates/lang-python/tests/snapshots",
    "crates/lang-ts/tests/snapshots",
];

struct Options {
    target: String,
    train: Vec<PathBuf>,
    /// Builds without tx0's own allocator (the `tx0-alloc` feature of the `tx0` crate).
    system_alloc: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut target = None;
    let mut train = Vec::new();
    let mut system_alloc = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let value = || format!("{arg} needs a value");
        match arg.as_str() {
            "--target" => target = Some(args.next().ok_or_else(value)?.clone()),
            "--train" => train.push(PathBuf::from(args.next().ok_or_else(value)?)),
            "--system-alloc" => system_alloc = true,
            _ => return Err(format!("unknown argument `{arg}`")),
        }
    }
    let target = match target {
        Some(target) => target,
        None => host()?,
    };
    Ok(Options { target, train, system_alloc })
}

pub(crate) fn run(root: &Path, args: &[String]) -> Vec<String> {
    match parse(args).and_then(|options| build(root, &options)) {
        Ok(binary) => {
            println!("{}", binary.display());
            Vec::new()
        }
        Err(problem) => vec![problem],
    }
}

fn build(root: &Path, options: &Options) -> Result<PathBuf, String> {
    let profdata = llvm_profdata()?;
    let work = crate::bench::target_dir(root).join("pgo");
    let profiles = work.join("profiles");
    let _ = fs::remove_dir_all(&profiles);
    fs::create_dir_all(&profiles).map_err(|e| format!("{}: {e}", profiles.display()))?;

    eprintln!("pgo: building the instrumented binary");
    let instrumented = cargo_build(
        root,
        options,
        &work.join("instrumented"),
        &format!("-Cprofile-generate={}", profiles.display()),
    )?;

    let cache = work.join("cache");
    let mut trees: Vec<PathBuf> = SAMPLES.iter().map(|dir| root.join(dir)).collect();
    trees.extend(options.train.iter().cloned());
    for tree in &trees {
        eprintln!("pgo: training on {}", tree.display());
        let _ = fs::remove_dir_all(&cache);
        for _ in 0..2 {
            train(&instrumented, &cache, tree)?;
        }
    }
    let _ = fs::remove_dir_all(&cache);

    let raw: Vec<PathBuf> = fs::read_dir(&profiles)
        .map_err(|e| format!("{}: {e}", profiles.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "profraw"))
        .collect();
    if raw.is_empty() {
        return Err("training wrote no profiles".into());
    }
    let merged = work.join("merged.profdata");
    let status = Command::new(&profdata)
        .arg("merge")
        .arg("-o")
        .arg(&merged)
        .args(&raw)
        .status()
        .map_err(|e| format!("{}: {e}", profdata.display()))?;
    if !status.success() {
        return Err("llvm-profdata merge failed".into());
    }

    eprintln!("pgo: building the optimized binary");
    // Cargo does not see a change of the profiles it is given, so a build left from other
    // profiles would be reused; the optimized build always starts from nothing.
    let optimized = work.join("optimized");
    let _ = fs::remove_dir_all(&optimized);
    cargo_build(root, options, &optimized, &format!("-Cprofile-use={}", merged.display())).and_then(|built| {
        let out = work.join(&options.target).join("dist");
        fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        let dest = out.join(built.file_name().unwrap_or_default());
        fs::copy(&built, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        strip(&dest, &options.target)?;
        Ok(dest)
    })
}

/// Removes the symbols of a finished binary, which the dist profile leaves in (see its
/// comment in Cargo.toml): `llvm-strip` from the `llvm-tools` component for Linux, the
/// system's `strip -x` for macOS, before any signing. Windows binaries carry no debug
/// information to remove.
fn strip(binary: &Path, target: &str) -> Result<(), String> {
    let mut command = if target.contains("linux") {
        let mut command = Command::new(llvm_tool("llvm-strip")?);
        command.arg("--strip-all");
        command
    } else if target.contains("apple") {
        let mut command = Command::new("strip");
        command.arg("-x");
        command
    } else {
        return Ok(());
    };
    let status = command.arg(binary).status().map_err(|e| format!("strip: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("stripping {} failed", binary.display())) }
}

/// Builds `tx0` with the dist profile and extra compiler flags, and returns the binary.
fn cargo_build(root: &Path, options: &Options, target_dir: &Path, flags: &str) -> Result<PathBuf, String> {
    let target = options.target.as_str();
    let rustflags = match env::var("RUSTFLAGS") {
        Ok(existing) if !existing.is_empty() => format!("{existing} {flags}"),
        _ => flags.to_owned(),
    };
    let status = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args([
            "build",
            "--quiet",
            "--locked",
            "--profile",
            "dist",
            "--package",
            "tx0",
            "--bin",
            "tx0",
            "--target",
            target,
        ])
        .args(if options.system_alloc { &["--no-default-features"][..] } else { &[] })
        .arg("--target-dir")
        .arg(target_dir)
        .env("RUSTFLAGS", rustflags)
        .current_dir(root)
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !status.success() {
        return Err(format!("building tx0 for {target} failed"));
    }
    Ok(target_dir.join(target).join("dist").join(format!("tx0{}", env::consts::EXE_SUFFIX)))
}

/// The threads of every training run. The profile depends on how the work is split, so a
/// fixed number gives every machine, a laptop or a CI runner, the same profile.
const TRAINING_THREADS: &str = "8";

/// Checks a tree with all rules. Findings make `tx0` exit with 1, which is fine here.
fn train(binary: &Path, cache: &Path, tree: &Path) -> Result<(), String> {
    let output = Command::new(binary)
        .args(["check", "--tier", "all", "--format", "json", "--root"])
        .arg(tree)
        .arg(tree)
        .env("TX0_CACHE", cache)
        .env("TX0_THREADS", TRAINING_THREADS)
        .output()
        .map_err(|e| format!("{}: {e}", binary.display()))?;
    match output.status.code() {
        Some(0 | 1) => Ok(()),
        _ => Err(format!(
            "training on {} failed: {}",
            tree.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

fn rustc(args: &[&str]) -> Result<String, String> {
    let output = Command::new(env::var("RUSTC").unwrap_or_else(|_| "rustc".into()))
        .args(args)
        .output()
        .map_err(|e| format!("rustc: {e}"))?;
    if !output.status.success() {
        return Err(format!("rustc {} failed", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn host() -> Result<String, String> {
    rustc(&["-vV"])?
        .lines()
        .find_map(|line| line.strip_prefix("host: ").map(str::to_owned))
        .ok_or_else(|| "rustc -vV names no host".into())
}

/// `llvm-profdata` of the active toolchain, from the `llvm-tools` component.
fn llvm_profdata() -> Result<PathBuf, String> {
    llvm_tool("llvm-profdata")
}

/// A tool of the `llvm-tools` component of the active toolchain.
fn llvm_tool(name: &str) -> Result<PathBuf, String> {
    let sysroot = rustc(&["--print", "sysroot"])?;
    let path = Path::new(&sysroot)
        .join("lib/rustlib")
        .join(host()?)
        .join("bin")
        .join(format!("{name}{}", env::consts::EXE_SUFFIX));
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("{} is missing; install it with `rustup component add llvm-tools`", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::{SAMPLES, parse};

    #[test]
    fn arguments_are_parsed() {
        let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let options =
            parse(&args(&["--target", "x86_64-unknown-linux-musl", "--train", "a", "--train", "b"])).unwrap();
        assert!(!options.system_alloc);
        assert!(parse(&args(&["--target", "x", "--system-alloc"])).unwrap().system_alloc);
        assert_eq!(options.target, "x86_64-unknown-linux-musl");
        assert_eq!(options.train.len(), 2);
        assert!(parse(&args(&["--target"])).is_err());
        assert!(parse(&args(&["--frobnicate"])).is_err());
    }

    #[test]
    fn the_samples_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for dir in SAMPLES {
            assert!(root.join(dir).is_dir(), "{dir}");
        }
    }
}
