//! Checking the corpus: every project at tier `all`, with the findings and the lines of code
//! of each project kept under `.work/results`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tx0_fingerprint::Fingerprint;
use tx0_rule::LanguagePack;

use super::paths::{EXCLUDE, excluded, is_test};
use super::{Corpus, Options, Project};

/// The configuration written into each project, so that `tx0 check` and the line counts
/// leave out the same files.
pub(crate) fn config() -> String {
    config_at("all")
}

/// The configuration of [`config`] with another tier.
pub(crate) fn config_at(tier: &str) -> String {
    let globs: Vec<String> = EXCLUDE.iter().map(|g| format!("\"{g}\"")).collect();
    format!("# Written by `cargo xtask calibrate`.\ntier = \"{tier}\"\nexclude = [{}]\n", globs.join(", "))
}

/// The language packs whose files are counted, as in a check.
pub(crate) fn packs() -> Vec<LanguagePack> {
    let mut packs =
        vec![tx0_go_rules::pack(), tx0_python_rules::pack(), tx0_java_rules::pack(), tx0_c_rules::pack()];
    packs.extend(tx0_ts_rules::packs());
    packs
}

/// The namespace of a pack's rules, such as `go` for `tx0/go:printf`; JavaScript,
/// TypeScript and TSX share `ts`.
pub(crate) fn namespace(pack: &LanguagePack) -> String {
    pack.rules.first().map_or_else(|| pack.language.name.to_owned(), |rule| rule_namespace(&rule.info().id))
}

pub(crate) fn rule_namespace(id: &str) -> String {
    id.split_once(':').map_or(id, |(ns, _)| ns).rsplit('/').next().unwrap_or(id).to_owned()
}

pub(crate) fn results(corpus: &Corpus, project: &Project) -> PathBuf {
    corpus.work().join("results").join(&project.lang).join(&project.name)
}

pub(crate) fn run(root: &Path, corpus: &Corpus, options: &Options) -> Vec<String> {
    let binary = if let Some(binary) = &options.binary {
        binary.clone()
    } else {
        if !crate::bench::build(root, &["tx0"]) {
            return vec!["building tx0 failed".into()];
        }
        crate::bench::target_dir(root).join("release/tx0")
    };
    let Ok(bytes) = fs::read(&binary) else { return vec![format!("cannot read {}", binary.display())] };
    let version = Fingerprint::of_bytes("tx0 calibrate binary", &bytes).to_hex();
    let projects: Vec<&Project> = corpus.present(options).collect();
    let packs = packs();
    let next = AtomicUsize::new(0);
    let problems = Mutex::new(Vec::new());
    let jobs = options.jobs.unwrap_or(4);
    thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                while let Some(project) = projects.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match check(corpus, project, &binary, &version, &packs) {
                        Ok(true) => println!("checked {}", project.key()),
                        Ok(false) => {}
                        Err(error) => {
                            problems.lock().expect("lock").push(format!("{}: {error}", project.key()));
                        }
                    }
                }
            });
        }
    });
    let mut problems = problems.into_inner().expect("lock");
    if options.cost {
        problems.extend(cost(root, corpus, &projects));
    }
    problems
}

/// Checks one project unless its results are from the same binary and commit. Returns
/// whether it ran.
fn check(
    corpus: &Corpus,
    project: &Project,
    binary: &Path,
    version: &str,
    packs: &[LanguagePack],
) -> Result<bool, String> {
    let tree = corpus.tree(project);
    let out = results(corpus, project);
    let key = format!(
        "{version} {}\n",
        fs::read_to_string(tree.join(super::fetch::MARKER)).unwrap_or_default().trim()
    );
    let key_file = out.with_extension("key");
    if fs::read_to_string(&key_file).is_ok_and(|k| k == key) {
        return Ok(false);
    }
    fs::create_dir_all(out.parent().expect("results have a parent")).map_err(|e| e.to_string())?;
    let config = config();
    if fs::read_to_string(tree.join("tx0.toml")).ok().as_deref() != Some(config.as_str()) {
        fs::write(tree.join("tx0.toml"), &config).map_err(|e| format!("cannot write tx0.toml: {e}"))?;
    }
    let cache = corpus.work().join("cache").join(&project.lang).join(&project.name);
    let output = Command::new(binary)
        .arg("check")
        .arg(&tree)
        .arg("--root")
        .arg(&tree)
        .args(["--tier", "all", "--format", "json", "--max-findings", "0"])
        .env("TX0_CACHE", &cache)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", binary.display()))?;
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(format!("tx0 failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    let json = String::from_utf8_lossy(&output.stdout);
    fs::write(out.with_extension("tsv"), super::stats::compact(&json)).map_err(|e| e.to_string())?;
    fs::write(out.with_extension("lines"), count_lines(&tree, packs)).map_err(|e| e.to_string())?;
    fs::write(&key_file, key).map_err(|e| e.to_string())?;
    // The cache of a whole corpus takes gigabytes; a rerun after a new binary starts over anyway.
    let _ = fs::remove_dir_all(&cache);
    Ok(true)
}

/// The files and lines of a tree per rule namespace, apart for code and tests, as
/// `namespace\tcode|test\tfiles\tlines` lines.
pub(crate) fn count_lines(tree: &Path, packs: &[LanguagePack]) -> String {
    let mut counts: std::collections::BTreeMap<(String, bool), (u64, u64)> =
        std::collections::BTreeMap::new();
    let mut stack = vec![tree.to_owned()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() {
                if entry.file_name() != ".git" {
                    stack.push(path);
                }
                continue;
            }
            let Some(relative) = path.strip_prefix(tree).ok().and_then(Path::to_str) else { continue };
            if !kind.is_file() || excluded(relative) {
                continue;
            }
            let Some(pack) = packs.iter().find(|p| p.handles(relative)) else { continue };
            let Ok(text) = fs::read_to_string(&path) else { continue };
            if (pack.generated)(&text) {
                continue;
            }
            let entry = counts.entry((namespace(pack), is_test(relative))).or_default();
            entry.0 += 1;
            entry.1 += text.lines().count() as u64;
        }
    }
    let mut out = String::new();
    for ((ns, test), (files, lines)) in counts {
        let _ = writeln!(out, "{ns}\t{}\t{files}\t{lines}", if test { "test" } else { "code" });
    }
    out
}

/// Measures what each rule costs with `rulecost`, one project at a time so that only one
/// tree is in memory, and keeps the sums in `.work/cost.tsv` as `namespace\trule\tnanos`
/// lines, with the whole analysis as rule `#analysis`.
fn cost(root: &Path, corpus: &Corpus, projects: &[&Project]) -> Vec<String> {
    if !crate::bench::build(root, &["xtask"]) {
        return vec!["building the rule cost benchmark failed".into()];
    }
    let mut sums: std::collections::BTreeMap<(String, String), u64> = std::collections::BTreeMap::new();
    let part = corpus.work().join("cost.part");
    let mut problems = Vec::new();
    for project in projects {
        let status = Command::new(crate::bench::target_dir(root).join("release/rulecost"))
            .args(["--top", "0", "--out"])
            .arg(&part)
            .arg(corpus.tree(project))
            .stdout(std::process::Stdio::null())
            .status();
        if !status.is_ok_and(|s| s.success()) {
            problems.push(format!("{}: measuring the rule costs failed", project.key()));
            continue;
        }
        for line in fs::read_to_string(&part).unwrap_or_default().lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            // The cost of a rule is its own work, measured when every shared fact is there.
            let nanos = match fields[..] {
                [_, "#analysis", total, ..] => total.parse().unwrap_or(0),
                [_, "#files", ..] => continue,
                [_, _, _, warm, ..] => warm.parse().unwrap_or(0),
                _ => continue,
            };
            *sums.entry((fields[0].to_owned(), fields[1].to_owned())).or_default() += nanos;
        }
    }
    let _ = fs::remove_file(&part);
    let mut out = String::new();
    for ((group, rule), nanos) in sums {
        let _ = writeln!(out, "{group}\t{rule}\t{nanos}");
    }
    if let Err(error) = fs::write(corpus.work().join("cost.tsv"), out) {
        problems.push(format!("cannot write the costs: {error}"));
    }
    problems
}
