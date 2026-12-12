//! `cargo xtask lint-architecture`: rules about the shape of the workspace that neither the
//! compiler nor clippy checks.
//!
//! - Crates form layers, listed in [`LAYERS`]. A crate depends only on crates of lower
//!   layers, so rule packs never depend on each other and nothing below the command line
//!   depends on it. Dev-dependencies are free: a test may use whatever it needs.
//! - Only `crates/sys` contains `unsafe` code. The compiler denies it everywhere else too;
//!   this check also catches a crate that allows it again. It reads the sources under
//!   `src/`, since the tests of a Rust front end hold Rust code as data.
//! - Library code does not call `unwrap`. Where a value is known to be there, `expect`
//!   says why; everywhere else the error is handled. Tests, examples and the tasks here
//!   are exempt.
//! - Helpers that every language needs live once, in `tx0-syntax` or `tx0-rule`, and are
//!   not defined again in a rule pack ([`SHARED`]).
//! - Files longer than [`LONG_FILE`] lines are reported, as a warning only: a long file
//!   is a hint to split it, not an error.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{crate_manifests, read, rust_files, shown};

/// The layer of every crate, by directory, from the bottom. A crate may depend on crates of
/// lower layers only.
const LAYERS: &[(&str, &[&str])] = &[
    ("foundation", &["budget"]),
    (
        "support",
        &[
            "testkit",
            "fingerprint",
            "glob",
            "json",
            "toml",
            "sys",
            "coverage",
            "net",
            "parallel",
            "sym",
            "regex",
        ],
    ),
    ("formats", &["format", "syntax", "ir", "store", "diagnostics", "rpc", "tui", "summary"]),
    (
        "files and front ends",
        &[
            "index",
            "dataflow",
            "metrics",
            "lang-c",
            "lang-cpp",
            "lang-csharp",
            "lang-css",
            "lang-go",
            "lang-html",
            "lang-java",
            "lang-kotlin",
            "lang-php",
            "lang-python",
            "lang-rust",
            "lang-sql",
            "lang-ts",
            "lang-xml",
            "lang-dockerfile",
            "lang-shell",
            "lang-hcl",
            "lang-yaml",
        ],
    ),
    ("configuration", &["config", "c-preprocess", "interproc", "models"]),
    ("project view", &["project"]),
    ("rule interface", &["rule"]),
    ("analyses", &["taint", "nullflow", "typestate"]),
    ("combined analyses", &["deep"]),
    (
        "rule packs",
        &[
            "rules-c",
            "rules-cpp",
            "rules-csharp",
            "rules-css",
            "rules-go",
            "rules-html",
            "rules-java",
            "rules-kotlin",
            "rules-php",
            "rules-python",
            "rules-rust",
            "rules-secrets",
            "rules-sql",
            "rules-ts",
            "rules-xml",
            "rules-dockerfile",
            "rules-terraform",
            "rules-shell",
            "rules-yaml",
        ],
    ),
    ("engines", &["check", "quality"]),
    ("command line", &["cli"]),
];

/// Dependencies within one layer that are there on purpose: the dependent crate, the crate
/// it uses, and why.
const SIDEWAYS: &[(&str, &str, &str)] =
    &[("rules-cpp", "rules-c", "C++ reuses the translation-unit view and the path analysis of C")];

/// Helpers that rule packs share, by name, with the crate that owns them.
const SHARED: &[(&str, &str)] = &[
    ("same_tokens", "syntax"),
    ("descendants_within", "syntax"),
    ("snippet", "syntax"),
    ("one_line", "rule"),
    ("nodes_of_kinds", "rule"),
    ("in_test_file", "rule"),
];

/// Lines from which a file is reported as long.
const LONG_FILE: usize = 1500;

/// Crates whose code may call `unwrap`: test support.
const UNWRAP_ALLOWED: &[&str] = &["testkit"];

/// The one crate that may contain `unsafe` code.
const UNSAFE_CRATE: &str = "sys";

/// Runs the checks. Problems fail the task; warnings are printed and do not.
pub(crate) fn run(root: &Path) -> Vec<String> {
    let (problems, warnings) = check(root);
    for warning in &warnings {
        eprintln!("lint-architecture: warning: {warning}");
    }
    problems
}

/// The problems and warnings of the workspace at `root`.
fn check(root: &Path) -> (Vec<String>, Vec<String>) {
    let mut problems = layering(root);
    let mut warnings = Vec::new();
    let files = rust_files(root);
    let test_modules = test_module_files(&files);
    for file in &files {
        let shown = shown(root, file);
        let text = read(file);
        let lines = text.lines().count();
        if lines > LONG_FILE {
            warnings.push(format!("{shown} has {lines} lines; consider splitting it"));
        }
        let Some(krate) = shown.strip_prefix("crates/").and_then(|rest| rest.split('/').next()) else {
            continue;
        };
        let code = code_only(&text);
        if krate != UNSAFE_CRATE
            && shown.contains("/src/")
            && let Some(line) = find_word(&code, "unsafe")
        {
            problems.push(format!("{shown}:{line} uses `unsafe`, which only crates/{UNSAFE_CRATE} may"));
        }
        let in_tests = test_modules.iter().any(|m| file.starts_with(m));
        let library = shown.contains("/src/") && !UNWRAP_ALLOWED.contains(&krate) && !in_tests;
        if library {
            for line in unwraps(&code) {
                problems.push(format!(
                    "{shown}:{line} calls `unwrap`; handle the error, or say with `expect` why it cannot happen"
                ));
            }
        }
        for (name, owner) in SHARED.iter().filter(|_| krate.starts_with("rules-")) {
            if let Some(line) = find_definition(&code, name) {
                problems
                    .push(format!("{shown}:{line} defines `{name}` again; use the one in crates/{owner}"));
            }
        }
    }
    (problems, warnings)
}

/// The dependencies of each crate that break the layers, and crates without a layer.
fn layering(root: &Path) -> Vec<String> {
    let layer_of: BTreeMap<&str, usize> =
        LAYERS.iter().enumerate().flat_map(|(i, (_, crates))| crates.iter().map(move |c| (*c, i))).collect();
    let mut by_package = BTreeMap::new();
    let mut manifests = Vec::new();
    for manifest in crate_manifests(root) {
        let Some(dir) = manifest.parent().filter(|d| d.parent() == Some(&root.join("crates"))) else {
            continue;
        };
        let dir = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = read(&manifest);
        if let Some(name) = package_name(&text) {
            by_package.insert(name, dir.clone());
        }
        manifests.push((dir, text));
    }
    let mut problems = Vec::new();
    for (dir, text) in &manifests {
        let Some(&layer) = layer_of.get(dir.as_str()) else {
            problems
                .push(format!("crates/{dir} has no layer; add it to LAYERS in xtask/src/architecture.rs"));
            continue;
        };
        for dependency in dependencies(text) {
            let Some(target) = by_package.get(&dependency) else { continue };
            let Some(&target_layer) = layer_of.get(target.as_str()) else { continue };
            let sideways =
                SIDEWAYS.iter().any(|(from, to, _)| *from == dir.as_str() && *to == target.as_str());
            if target_layer > layer || (target_layer == layer && !sideways) {
                problems.push(format!(
                    "crates/{dir} ({}) depends on crates/{target} ({}), which is not in a lower layer",
                    LAYERS[layer].0, LAYERS[target_layer].0
                ));
            }
        }
    }
    problems
}

fn package_name(manifest: &str) -> Option<String> {
    let line = manifest.lines().find(|line| line.starts_with("name = "))?;
    Some(line.trim_start_matches("name = ").trim_matches('"').to_owned())
}

/// The names of the `[dependencies]` of a manifest, not of its dev- or build-dependencies.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut inside = false;
    let mut names = Vec::new();
    for line in manifest.lines() {
        if line.starts_with('[') {
            inside = line == "[dependencies]";
        } else if inside
            && let Some((name, _)) = line.split_once(['.', ' ', '='])
            && !name.is_empty()
            && !name.starts_with('#')
        {
            names.push(name.to_owned());
        }
    }
    names
}

/// Whether a line is an attribute that compiles what follows only for tests:
/// `#[cfg(test)]`, or `#[cfg(all(test, ...))]`.
fn test_only(line: &str) -> bool {
    let line = line.trim();
    line == "#[cfg(test)]" || (line.starts_with("#[cfg(all(test,") && line.ends_with(")]"))
}

/// The files and directories of modules declared under `#[cfg(test)]`, such as
/// `#[cfg(test)] mod tests;`.
fn test_module_files(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for file in files {
        let text = read(file);
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            if !test_only(line) {
                continue;
            }
            let Some(next) = lines.next() else { break };
            let Some(name) = next.trim().strip_prefix("mod ").and_then(|rest| rest.strip_suffix(';')) else {
                continue;
            };
            let dir = module_dir(file);
            out.push(dir.join(format!("{name}.rs")));
            out.push(dir.join(name));
        }
    }
    out
}

/// The directory of the modules a file declares: its own for `lib.rs`, `main.rs` and
/// `mod.rs`, else a directory named after it.
fn module_dir(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new("")).to_owned();
    match file.file_stem().and_then(|s| s.to_str()) {
        Some("lib" | "main" | "mod") | None => parent,
        Some(stem) => parent.join(stem),
    }
}

/// The source with comments, strings and character literals blanked out and the items
/// under `#[cfg(test)]` removed, line breaks kept, so that what is found is code and its
/// line numbers are those of the file.
fn code_only(text: &str) -> String {
    without_tests(&blank_literals(text))
}

/// Replaces comments and the contents of string and character literals with spaces.
fn blank_literals(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let blank = |out: &mut String, c: char| out.push(if c == '\n' { '\n' } else { ' ' });
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
                out.push(' ');
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    blank(&mut out, chars[i]);
                    i += 1;
                }
            }
        } else if let Some(hashes) = raw_string_start(&chars, i) {
            // `r"`, `r#"`, `br"` and so on, up to the quote and as many hashes.
            let open = chars[i..].iter().position(|&c| c == '"').unwrap_or(0) + 1;
            out.extend(std::iter::repeat_n(' ', open));
            i += open;
            while i < chars.len() {
                if chars[i] == '"'
                    && chars[i + 1..].iter().take(hashes).filter(|&&c| c == '#').count() == hashes
                {
                    out.extend(std::iter::repeat_n(' ', hashes + 1));
                    i += hashes + 1;
                    break;
                }
                blank(&mut out, chars[i]);
                i += 1;
            }
        } else if c == '"' {
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                let skip = if chars[i] == '\\' { 2 } else { 1 };
                for &c in chars.iter().skip(i).take(skip) {
                    blank(&mut out, c);
                }
                i += skip;
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' && next == Some('\\') {
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                let skip = if chars[i] == '\\' { 2 } else { 1 };
                out.extend(std::iter::repeat_n(' ', skip));
                i += skip;
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
            out.push_str("   ");
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The number of hashes of a raw string literal that starts at `i`, if one does.
fn raw_string_start(chars: &[char], i: usize) -> Option<usize> {
    if i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_') {
        return None;
    }
    let mut j = i;
    if chars.get(j) == Some(&'b') || chars.get(j) == Some(&'c') {
        j += 1;
    }
    if chars.get(j) != Some(&'r') {
        return None;
    }
    j += 1;
    let hashes = chars[j..].iter().take_while(|&&c| c == '#').count();
    (chars.get(j + hashes) == Some(&'"')).then_some(hashes)
}

/// Removes the items under `#[cfg(test)]`: a declaration up to its semicolon, or a block up
/// to the closing brace at the indentation of the attribute.
fn without_tests(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut lines = code.lines();
    while let Some(line) = lines.next() {
        out.push_str(line);
        out.push('\n');
        if !test_only(line) {
            continue;
        }
        let indent = &line[..line.len() - line.trim_start().len()];
        let close = format!("{indent}}}");
        // Further attributes, then the item: one line up to its semicolon, or a block up to
        // its closing brace.
        let mut block = false;
        for item in lines.by_ref() {
            out.push('\n');
            let item = item.trim_end();
            if block {
                if item == close {
                    break;
                }
            } else if !item.trim_start().starts_with("#[") {
                if (item.ends_with(';') && !item.contains('{')) || (item.contains('{') && item.ends_with('}'))
                {
                    break;
                }
                block = true;
            }
        }
    }
    out
}

/// The line of the first use of `word` as a word of its own.
fn find_word(code: &str, word: &str) -> Option<usize> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    code.lines()
        .position(|line| {
            line.match_indices(word).any(|(at, _)| {
                !line[..at].chars().next_back().is_some_and(ident)
                    && !line[at + word.len()..].chars().next().is_some_and(ident)
            })
        })
        .map(|i| i + 1)
}

/// The lines that call `.unwrap()`.
fn unwraps(code: &str) -> Vec<usize> {
    code.lines().enumerate().filter(|(_, line)| line.contains(".unwrap()")).map(|(i, _)| i + 1).collect()
}

/// The line where a function `name` is defined.
fn find_definition(code: &str, name: &str) -> Option<usize> {
    let generic = format!("fn {name}<");
    let plain = format!("fn {name}(");
    code.lines().position(|line| line.contains(&plain) || line.contains(&generic)).map(|i| i + 1)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tx0_testkit::TempDir;

    use super::{check, code_only, dependencies, find_word, unwraps};

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn manifest(name: &str, dependencies: &[&str]) -> String {
        let lines: String = dependencies.iter().map(|d| [*d, ".workspace = true\n"].concat()).collect();
        format!(
            "[package]\nname = \"{name}\"\n\n[dependencies]\n{lines}\n[dev-dependencies]\ntx0-cli.workspace = true\n"
        )
    }

    #[test]
    fn test_modules_under_conditions_are_tests() {
        assert!(super::test_only("#[cfg(test)]"));
        assert!(super::test_only("    #[cfg(all(test, unix))]"));
        assert!(!super::test_only("#[cfg(unix)]"));
        assert!(!super::test_only("#[cfg(not(test))]"));
    }

    #[test]
    fn comments_strings_and_tests_are_not_code() {
        let text = "let a = \"x.unwrap()\"; // unsafe\nlet b = r#\"unsafe \"q\" \"#;\nlet c = '\\'';\nlet d: &'a str = x.unwrap();\n#[cfg(test)]\nmod tests {\n    use super::x;\n    fn f() { x.unwrap() }\n}\nfn g() {}\n";
        let code = code_only(text);
        assert_eq!(code.lines().count(), text.lines().count(), "{code}");
        assert_eq!(find_word(&code, "unsafe"), None, "{code}");
        assert_eq!(unwraps(&code), [4], "{code}");
        assert!(code.contains("fn g()"), "{code}");
    }

    #[test]
    fn only_normal_dependencies_count() {
        let text = manifest("tx0-a", &["tx0-b", "blake3"]);
        assert_eq!(dependencies(&text), ["tx0-b", "blake3"]);
    }

    #[test]
    fn layers_unsafe_and_unwrap_are_checked() {
        let dir = TempDir::new();
        let root = dir.path();
        write(root, "xtask/Cargo.toml", "[package]\nname = \"xtask\"\n");
        write(root, "crates/syntax/Cargo.toml", &manifest("tx0-syntax", &["tx0-rule"]));
        write(root, "crates/rule/Cargo.toml", &manifest("tx0-rule", &["tx0-syntax"]));
        write(root, "crates/cli/Cargo.toml", &manifest("tx0-cli", &["tx0-rule"]));
        write(root, "crates/extra/Cargo.toml", &manifest("tx0-extra", &[]));
        write(root, "crates/rule/src/lib.rs", "pub fn f(x: Option<u8>) -> u8 { x.unwrap() }\n");
        write(root, "crates/syntax/src/lib.rs", "pub fn g() { unsafe { } }\n#[cfg(test)]\nmod tests;\n");
        write(root, "crates/syntax/src/tests/mod.rs", "mod more;\n");
        write(root, "crates/syntax/src/tests/more.rs", "fn t() { Some(1).unwrap(); }\n");
        let (problems, _) = check(root);
        assert_eq!(
            problems,
            [
                "crates/extra has no layer; add it to LAYERS in xtask/src/architecture.rs",
                "crates/syntax (formats) depends on crates/rule (rule interface), which is not in a lower layer",
                "crates/rule/src/lib.rs:1 calls `unwrap`; handle the error, or say with `expect` why it cannot happen",
                "crates/syntax/src/lib.rs:1 uses `unsafe`, which only crates/sys may",
            ]
        );
    }
}
