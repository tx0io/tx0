//! Sets `TX0_SOURCES`, a fingerprint of the sources the binary is built from.
//!
//! Cached results are keyed by the version of the tool and by this fingerprint, so a build
//! with changed rules, parsers or measures never reuses what an older build stored, even
//! when no version was raised. The fingerprint covers every file of the workspace crates
//! except their integration tests, the lock file and the toolchain, read in a fixed order,
//! so equal sources give equal fingerprints on every machine.

use std::fs;
use std::path::{Path, PathBuf};

use tx0_fingerprint::StableHasher;

const DOMAIN: &str = "tx0 build sources v1";

/// The files besides the crates that decide what the binary does.
const WORKSPACE_FILES: [&str; 3] = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"];

fn main() {
    let manifest =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let root = manifest.parent().and_then(Path::parent).expect("the crate lives in <workspace>/crates/cli");
    let crates = root.join("crates");
    println!("cargo::rerun-if-changed={}", crates.display());
    let mut files = Vec::new();
    collect(&crates, &mut files);
    for name in WORKSPACE_FILES {
        let path = root.join(name);
        println!("cargo::rerun-if-changed={}", path.display());
        files.push(path);
    }
    files.sort();
    let mut hasher = StableHasher::new(DOMAIN);
    for path in &files {
        let relative = path.strip_prefix(root).expect("collected below the root");
        hasher.write(&relative.to_string_lossy().replace('\\', "/"));
        // A file that cannot be read, such as one removed while the build runs, counts as
        // empty; the next build sees the change.
        let content = fs::read(path).unwrap_or_default();
        hasher.write(&content.len());
        hasher.write_raw(&content);
    }
    println!("cargo::rustc-env=TX0_SOURCES={}", hasher.finish().to_hex());
}

/// Every file below `dir`, leaving out the integration tests of crates and build output.
fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            let name = entry.file_name();
            if name != "tests" && name != "target" {
                collect(&path, files);
            }
        } else if kind.is_file() {
            files.push(path);
        }
    }
}
