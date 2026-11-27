//! Real code, named by directories in an environment variable, separated by `:`.

use std::fs;
use std::path::{Path, PathBuf};

/// The directories named by the variable `name`.
pub(crate) fn roots(name: &str) -> Vec<PathBuf> {
    let roots = std::env::var(name).unwrap_or_else(|_| panic!("{name} names directories"));
    roots.split(':').filter(|root| !root.is_empty()).map(PathBuf::from).collect()
}

/// The C sources and headers under `dir`, sorted, without hidden directories.
pub(crate) fn sources(dir: &Path, headers: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(dir, headers, &mut out);
    out
}

fn walk(dir: &Path, headers: bool, out: &mut Vec<PathBuf>) {
    if dir.is_file() {
        out.push(dir.to_owned());
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            walk(&path, headers, out);
        } else if name.ends_with(".c") || headers && name.ends_with(".h") {
            out.push(path);
        }
    }
}
