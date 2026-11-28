#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use tx0_syntax::SyntaxTree;

/// Parses and checks the invariants every tree must satisfy: structural validity and
/// printing back to the input.
pub(crate) fn check(text: &[u8]) -> SyntaxTree {
    let tree = tx0_kotlin::parse(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    tree
}

pub(crate) fn error_list(tree: &SyntaxTree) -> String {
    tree.errors().iter().map(|error| error.to_string() + "\n").collect()
}

/// Asserts that the text parses without errors and returns the tree.
pub(crate) fn check_clean(text: &str) -> SyntaxTree {
    let tree = check(text.as_bytes());
    assert!(tree.errors().is_empty(), "unexpected errors:\n{}in\n{text}", error_list(&tree));
    tree
}

/// The Kotlin sources and scripts under `dir`, in a fixed order.
pub(crate) fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if !name.starts_with('.') {
                sources(&path, out);
            }
        } else if name.ends_with(".kt") || name.ends_with(".kts") {
            out.push(path);
        }
    }
}

/// The directories named by an environment variable, separated by `:`.
pub(crate) fn roots(variable: &str) -> Vec<String> {
    let roots = std::env::var(variable).unwrap_or_else(|_| panic!("{variable} names directories"));
    roots.split(':').filter(|root| !root.is_empty()).map(str::to_owned).collect()
}
