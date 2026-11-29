//! Repository tasks that do not fit into the compiler or clippy.
//!
//! `cargo xtask policy` verifies that
//!
//! - every crate from outside the repository is listed in `dependencies.toml`, and every
//!   listed crate is still used,
//! - every workspace crate inherits the workspace lints and has a description,
//! - only `crates/sys` allows `unsafe` code,
//! - no source or documentation file carries keys or the stock headings of another
//!   analyzer's rule catalog: rules here are written from their own descriptions, and a
//!   mapping to other catalogs, where one is kept, lives outside the repository.
//!
//! `cargo xtask lint-architecture` checks the layers of the crates, that only `crates/sys`
//! has `unsafe` code, that library code does not call `unwrap`, and that shared helpers are
//! not defined again; see [`architecture`].
//!
//! `cargo xtask docs [--check]` writes `docs/rules.md` and `docs/packs.md` from the rule catalog, or checks that
//! it is current.
//!
//! `cargo xtask rules-audit [--write]` checks the metadata, tests and organization of every
//! rule of every pack, and with `--write` updates the counts in `docs/rules-audit.md`.
//!
//! `cargo xtask unicode <dir>` writes the width table of `crates/tui` from the Unicode
//! Character Database files in `<dir>`.
//! `cargo xtask release <version>` sets the workspace version in `Cargo.toml` and
//! `Cargo.lock` and opens a section for it in `CHANGELOG.md`.
//!
//! `cargo xtask bench` measures single stages on the sample files of the repository and
//! checks their budgets; CI runs it. `cargo xtask bench check <dir>...` measures cold and
//! warm `tx0 check` on real trees, for comparing builds. `cargo xtask bench rules <dir>...`
//! measures what each rule costs on real trees and lists the costliest rules per language.
//! `cargo xtask bench <dir>...` measures `tx0 status` on real trees and checks the latency
//! budgets.
//!
//! `cargo xtask triggers [--write]` proposes the triggers of rules from their source, and
//! writes them with `--write`.
//!
//! `cargo xtask calibrate fetch|run|sample|record|report` measures the rules on a corpus of
//! real projects and keeps the verdicts on their findings; see `docs/calibration/README.md`.
//!
//! `cargo xtask pgo [--target TRIPLE] [--train DIR]... [--system-alloc]` builds `tx0` with
//! profile-guided optimization, trained on the source samples in this repository;
//! `--system-alloc` leaves out tx0's own allocator.
//!
//! `cargo xtask bench warm <dir>` times `tx0 check` with nothing changed, on any system.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod architecture;
mod audit;
mod bench;
mod budgets;
mod calibrate;
mod corpus;
mod docs;
mod hookbench;
mod measure;
mod pgo;
mod release;
mod samples;
mod triggers;
mod unicode;
mod warm;

fn main() -> ExitCode {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lives in the workspace").to_owned();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(problems) = run(&root, &args) {
        report(&args[0], &problems)
    } else {
        eprintln!("{USAGE}");
        ExitCode::FAILURE
    }
}

const USAGE: &str = "usage: cargo xtask policy | cargo xtask lint-architecture | cargo xtask docs [--check] | \
                     cargo xtask rules-audit [--write] | cargo xtask release <version> | \
                     cargo xtask bench [<dir>...] | \
                     cargo xtask bench check [--binary PATH]... [--tier T]... [--runs N] DIR... | \
                     cargo xtask bench hook [--binary PATH] [--runs N] DIR[=FILE]... | \
                     cargo xtask bench rules [--jobs N] [--top N] [--out FILE] [--budget PERCENT] DIR... | \
                     cargo xtask bench parse [--rounds N] [--per-file] DIR... | \
                     cargo xtask bench warm DIR [--runs N] [--budget-ms MS] | \
                     cargo xtask unicode <dir> | \
                     cargo xtask triggers [--write] [DIR...] | \
                     cargo xtask calibrate fetch|run|sample|record|report|certainty [options] | \
                     cargo xtask pgo [--target TRIPLE] [--train DIR]... [--system-alloc]";

/// Builds the `rulecost` binary and runs it with `args`: the cost of each rule on real trees.
fn rule_costs(root: &Path, args: &[String]) -> Vec<String> {
    if !bench::build(root, &["xtask"]) {
        return vec!["building the rule cost benchmark failed".into()];
    }
    match std::process::Command::new(crate::bench::target_dir(root).join("release/rulecost"))
        .args(args)
        .status()
    {
        Ok(status) if status.success() => Vec::new(),
        Ok(_) => vec!["rules above their budget, or the measurement failed".into()],
        Err(error) => vec![format!("cannot run the rule cost benchmark: {error}")],
    }
}

/// Builds the `parsecost` binary and runs it with `args`: parsing alone on real trees, with
/// a hash of the trees it makes.
fn parse_costs(root: &Path, args: &[String]) -> Vec<String> {
    if !bench::build(root, &["xtask"]) {
        return vec!["building the parse benchmark failed".into()];
    }
    match std::process::Command::new(crate::bench::target_dir(root).join("release/parsecost"))
        .args(args)
        .status()
    {
        Ok(status) if status.success() => Vec::new(),
        Ok(_) => vec!["the parse measurement failed".into()],
        Err(error) => vec![format!("cannot run the parse benchmark: {error}")],
    }
}

/// Runs a task and returns its problems, or `None` if the arguments name no task.
fn run(root: &Path, args: &[String]) -> Option<Vec<String>> {
    match args.split_first() {
        Some((command, [])) if command == "policy" => Some(policy(root)),
        Some((command, [])) if command == "rules-audit" => Some(audit::run(root, false)),
        Some((command, [flag])) if command == "rules-audit" && flag == "--write" => {
            Some(audit::run(root, true))
        }
        Some((command, rest)) if command == measure::HELPER => Some(measure::helper(rest)),
        Some((command, [])) if command == "lint-architecture" => Some(architecture::run(root)),
        Some((command, [version])) if command == "release" => Some(release::run(root, version)),
        Some((command, [sub, rest @ ..])) if command == "bench" && sub == "warm" => {
            Some(warm::run_check(root, rest))
        }
        Some((command, [dir])) if command == "unicode" => Some(unicode::run(root, Path::new(dir))),
        Some((command, rest)) if command == "pgo" => Some(pgo::run(root, rest)),
        Some((command, rest)) if command == "triggers" => Some(triggers::run(root, rest)),
        Some((command, [])) if command == "bench" => Some(budgets::run(root)),
        Some((command, [sub, rest @ ..])) if command == "bench" && sub == "rules" && !rest.is_empty() => {
            Some(rule_costs(root, rest))
        }
        Some((command, [sub, rest @ ..])) if command == "bench" && sub == "parse" && !rest.is_empty() => {
            Some(parse_costs(root, rest))
        }
        Some((command, [sub, rest @ ..])) if command == "bench" && sub == "hook" => {
            hookbench::parse(rest).map(|options| hookbench::run(root, &options))
        }
        Some((command, [sub, rest @ ..])) if command == "bench" && sub == "check" => {
            corpus::parse(rest).map(|options| corpus::run(root, options))
        }
        Some((command, dirs)) if command == "bench" => Some(bench::run(root, dirs)),
        Some((command, rest)) if command == "calibrate" => calibrate::run(root, rest),
        Some((command, rest)) if command == "docs" && (rest.is_empty() || rest == ["--check"]) => {
            Some(docs::run(root, !rest.is_empty()))
        }
        _ => None,
    }
}

fn report(task: &str, problems: &[String]) -> ExitCode {
    if problems.is_empty() {
        return ExitCode::SUCCESS;
    }
    for problem in problems {
        eprintln!("{task}: {problem}");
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
        let shown = shown(root, &manifest);
        if !text.contains("[lints]\nworkspace = true") {
            problems.push(format!("{shown} does not inherit the workspace lints"));
        }
        if !text.lines().any(|line| line.starts_with("description = ")) {
            problems.push(format!("{shown} has no description"));
        }
    }
    for file in rust_files(root) {
        let shown = shown(root, &file);
        if read(&file).contains(concat!("allow(", "unsafe_code)")) && !shown.starts_with(UNSAFE_CRATE) {
            problems.push(format!("{shown} allows unsafe code, which only {UNSAFE_CRATE} may"));
        }
    }
    for file in text_files(root) {
        let shown = shown(root, &file);
        if let Some(key) = foreign_rule_key(&read(&file)) {
            problems.push(format!("{shown} mentions `{key}`, a key of another rule catalog"));
        }
    }
    // The certainty table that crates/cli includes follows the stored verdicts.
    if root.join(calibrate::VERDICTS).is_file() {
        problems.extend(calibrate::run(root, &["certainty".into(), "--check".into()]).unwrap_or_default());
    }
    problems
}

/// The first key of another analyzer's rule catalog in `text`: `S` and three to five digits
/// as a word of their own, or one of that catalog's key prefixes. Also the stock
/// headings of that catalog's rule pages, which have no place in this project's own texts.
fn foreign_rule_key(text: &str) -> Option<String> {
    for prefix in [concat!("RSP", "EC"), concat!("squ", "id:")] {
        if text.contains(prefix) {
            return Some(prefix.to_owned());
        }
    }
    let lower = text.to_lowercase();
    for phrase in [
        concat!("noncompliant ", "code example"),
        concat!("compliant ", "solution"),
        concat!("ask yourself ", "whether"),
        concat!("sensitive ", "code example"),
        concat!("recommended secure ", "coding practices"),
    ] {
        if lower.contains(phrase) {
            return Some(phrase.to_owned());
        }
    }
    let bytes = text.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    // The catalog's name in any case, but only as a word of its own: `ParameterSpec` is fine.
    let catalog = concat!("rsp", "ec");
    for (i, _) in lower.match_indices(catalog) {
        let before = i.checked_sub(1).map(|j| lower.as_bytes()[j]);
        let after = lower.as_bytes().get(i + catalog.len()).copied();
        if !before.is_some_and(word) && !after.is_some_and(word) {
            return Some(catalog.to_owned());
        }
    }
    for (i, &b) in bytes.iter().enumerate() {
        if b != b'S' || (i > 0 && word(bytes[i - 1])) {
            continue;
        }
        let digits = bytes[i + 1..].iter().take_while(|d| d.is_ascii_digit()).count();
        let after = bytes.get(i + 1 + digits).copied();
        if (3..=5).contains(&digits) && !after.is_some_and(word) {
            return Some(text[i..=i + digits].to_owned());
        }
    }
    None
}

/// The files a reader of the repository sees as its code and documentation: every `.rs` file
/// of the crates, the Markdown files at the root and every Markdown file under `docs/`. The
/// tasks here are left out, since this check has to name what it looks for.
fn text_files(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> =
        rust_files(root).into_iter().filter(|f| !f.starts_with(root.join("xtask"))).collect();
    let markdown = |path: &Path| path.extension().is_some_and(|e| e == "md");
    if let Ok(entries) = fs::read_dir(root) {
        files.extend(entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_file() && markdown(p)));
    }
    let mut pending = vec![root.join("docs")];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for path in entries.filter_map(Result::ok).map(|e| e.path()) {
            if path.is_dir() {
                pending.push(path);
            } else if markdown(&path) {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// A path relative to the root, separated by `/` on every system.
fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).display().to_string().replace('\\', "/")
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tx0_testkit::TempDir;

    use super::{external_packages, foreign_rule_key, policy, run, sections};

    const MANIFEST: &str =
        "[package]\nname = \"x\"\ndescription = \"A crate.\"\n\n[lints]\nworkspace = true\n";

    const LOCK: &str = "version = 4\n\n[[package]]\nname = \"blake3\"\nversion = \"1.8.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"tx0-sys\"\nversion = \"0.0.0\"\n\n[[package]]\nname = \"gitdep\"\nversion = \"0.1.0\"\nsource = \"git+https://example.com/gitdep\"\n";

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A workspace that passes the policy.
    fn workspace() -> TempDir {
        let dir = TempDir::new();
        let root = dir.path();
        write(root, "Cargo.lock", LOCK);
        write(root, "dependencies.toml", "# why\n\n[blake3]\nreason = \"x\"\n\n[gitdep]\nreason = \"y\"\n");
        write(root, "xtask/Cargo.toml", MANIFEST);
        write(root, "crates/a/Cargo.toml", MANIFEST);
        write(root, "crates/a/src/lib.rs", "pub fn f() {}\n");
        write(root, "crates/sys/Cargo.toml", MANIFEST);
        write(root, "crates/sys/src/lib.rs", concat!("#![allow(", "unsafe_code)]\n"));
        fs::create_dir_all(root.join("crates/not-a-crate")).unwrap();
        dir
    }

    #[test]
    fn lock_files_and_lists_are_read() {
        let packages: Vec<String> = external_packages(LOCK).into_iter().collect();
        assert_eq!(packages, ["blake3", "gitdep"], "path packages have no source");
        let listed: Vec<String> = sections("[a]\nx = 1\n[b-c]\n# [d]\n [e]\n").into_iter().collect();
        assert_eq!(listed, ["a", "b-c"]);
    }

    #[test]
    fn a_workspace_that_follows_the_rules_passes() {
        let dir = workspace();
        assert_eq!(policy(dir.path()), Vec::<String>::new());
    }

    #[test]
    fn keys_of_other_rule_catalogs_are_found() {
        assert_eq!(foreign_rule_key("maps to S0001 there").as_deref(), Some("S0001"));
        assert_eq!(foreign_rule_key("(S000)").as_deref(), Some("S000"));
        assert_eq!(foreign_rule_key(concat!("see RSP", "EC-12")).as_deref(), Some(concat!("RSP", "EC")));
        assert_eq!(foreign_rule_key(concat!("squ", "id:S00")).as_deref(), Some(concat!("squ", "id:")));
        assert!(foreign_rule_key(concat!("## Noncompliant ", "Code Example")).is_some());
        for clean in
            ["S12", "S123456", "XS1234", "S1234x", "S_1234", "u8 S", "Sum1234", "a compliant file", ""]
        {
            assert_eq!(foreign_rule_key(clean), None, "{clean}");
        }
    }

    #[test]
    fn a_catalog_key_in_code_or_docs_fails_the_policy() {
        let dir = workspace();
        write(dir.path(), "crates/a/src/rule.rs", "// like S0002\n");
        write(dir.path(), "docs/rules.md", "nothing here\n");
        let problems = policy(dir.path());
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("crates/a/src/rule.rs") && problems[0].contains("S0002"));
        write(dir.path(), "crates/a/src/rule.rs", "// clean\n");
        write(dir.path(), "docs/rules.md", "S0003\n");
        assert_eq!(policy(dir.path()).len(), 1);
        write(dir.path(), "docs/rules.md", "clean\n");
        write(dir.path(), "docs/deep/page.md", "S0003\n");
        write(dir.path(), "README.md", "clean\n");
        assert_eq!(policy(dir.path()).len(), 1, "nested docs are checked");
        write(dir.path(), "docs/deep/page.md", "clean\n");
        write(dir.path(), "CONTRIBUTING.md", "S0003\n");
        assert_eq!(policy(dir.path()).len(), 1, "root Markdown is checked");
    }

    #[test]
    fn this_workspace_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(policy(root), Vec::<String>::new());
    }

    #[test]
    fn every_kind_of_violation_is_reported() {
        let dir = workspace();
        let root = dir.path();
        write(root, "dependencies.toml", "[blake3]\nreason = \"x\"\n\n[unused]\nreason = \"z\"\n");
        write(root, "crates/a/Cargo.toml", "[package]\nname = \"a\"\n");
        write(root, "crates/a/src/deep/inner.rs", concat!("#![allow(", "unsafe_code)]\n"));
        write(root, "xtask/src/main.rs", "fn main() {}\n");
        let problems = policy(root);
        assert_eq!(
            problems,
            [
                "`gitdep` is not listed in dependencies.toml",
                "`unused` is listed in dependencies.toml but no longer used",
                "crates/a/Cargo.toml does not inherit the workspace lints",
                "crates/a/Cargo.toml has no description",
                "crates/a/src/deep/inner.rs allows unsafe code, which only crates/sys/ may",
            ]
        );
    }

    #[test]
    #[should_panic(expected = "cannot read")]
    fn a_missing_lock_file_is_reported() {
        let dir = TempDir::new();
        let _ = policy(dir.path());
    }

    #[test]
    fn arguments_choose_the_task() {
        let dir = workspace();
        let args = |list: &[&str]| -> Vec<String> { list.iter().map(|s| (*s).to_owned()).collect() };
        assert_eq!(run(dir.path(), &args(&["policy"])), Some(Vec::new()));
        for wrong in [
            &[][..],
            &["policy", "extra"],
            &["bench", "check"],
            &["docs", "--chek"],
            &["frobnicate"],
            &["release"],
        ] {
            assert_eq!(run(dir.path(), &args(wrong)), None, "{wrong:?}");
        }
        assert_eq!(run(dir.path(), &args(&["docs"])), Some(Vec::new()));
        assert_eq!(run(dir.path(), &args(&["docs", "--check"])), Some(Vec::new()));
    }
}
