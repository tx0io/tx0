#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use tx0_glob::glob_match;
use tx0_index::ignore::{Rules, Verdict};
use tx0_index::{Index, Options};
use tx0_testkit::{Rng, TempDir, for_each_seed};

#[test]
fn globs() {
    let cases: &[(&str, &str, bool)] = &[
        ("*.rs", "main.rs", true),
        ("*.rs", "src/main.rs", false),
        ("a?c", "abc", true),
        ("a?c", "a/c", false),
        ("[abc].txt", "b.txt", true),
        ("[!abc].txt", "b.txt", false),
        ("[a-c]x", "bx", true),
        ("[]]x", "]x", true),
        ("[x", "[x", true),
        ("\\*", "*", true),
        ("\\*", "a", false),
        ("**/foo", "foo", true),
        ("**/foo", "a/b/foo", true),
        ("a/**", "a/x/y", true),
        ("a/**", "a", false),
        ("a/**/b", "a/b", true),
        ("a/**/b", "a/x/y/b", true),
        ("a/**/b", "a/xb", false),
        ("x**y", "xaay", true),
        ("x**y", "xa/ay", false),
        ("**", "any/thing", true),
    ];
    for &(glob, path, expected) in cases {
        assert_eq!(glob_match(glob.as_bytes(), path.as_bytes()), expected, "{glob} on {path}");
    }
}

#[test]
fn pathological_globs_stay_fast() {
    let glob = "*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*b".as_bytes();
    let path = "a".repeat(2000);
    assert!(!glob_match(glob, path.as_bytes()));
}

#[test]
fn rules_follow_git() {
    let rules =
        Rules::parse(b"# comment\n\n*.log\n!keep.log\nbuild/\n/root-only\ndocs/*.md\n\\#hash\ntrailing\\ \n");
    let cases = [
        ("x.log", false, Verdict::Ignored),
        ("a/keep.log", false, Verdict::Included),
        ("build", true, Verdict::Ignored),
        ("build", false, Verdict::Unmatched),
        ("root-only", false, Verdict::Ignored),
        ("sub/root-only", false, Verdict::Unmatched),
        ("docs/a.md", false, Verdict::Ignored),
        ("x/docs/a.md", false, Verdict::Unmatched),
        ("#hash", false, Verdict::Ignored),
        ("trailing ", false, Verdict::Ignored),
        ("other", false, Verdict::Unmatched),
    ];
    for (path, is_dir, expected) in cases {
        assert_eq!(rules.check(path, is_dir), expected, "{path}");
    }
}

/// Generated trees with generated ignore files, compared with what git itself lists as
/// untracked and not ignored. Skipped where git is not installed.
#[test]
fn matches_git_on_generated_trees() {
    const NAMES: [&str; 6] = ["a", "b.txt", "c.log", "dir", "x.md", "build"];
    const PATTERNS: [&str; 16] = [
        "*.log",
        "!c.log",
        "build/",
        "/a",
        "dir/*",
        "!dir/b.txt",
        "**/x.md",
        "*.txt",
        "dir/**/a",
        "b*",
        "!b.txt",
        "[ab]",
        "/dir/",
        "?.md",
        "build",
        "dir/",
    ];
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    for_each_seed(60, |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let root = dir.path();
        git(root, &["init", "-q"]);
        let mut files = BTreeSet::new();
        for _ in 0..=rng.below(25) {
            let depth = rng.below(3) as usize;
            let mut path: Vec<&str> = (0..depth).map(|_| *rng.pick(&["dir", "sub", "build"])).collect();
            path.push(rng.pick(&NAMES));
            let path = path.join("/");
            // A name cannot be both a file and a directory.
            if files
                .iter()
                .any(|f: &String| f.starts_with(&format!("{path}/")) || path.starts_with(&format!("{f}/")))
            {
                continue;
            }
            let full = root.join(&path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            if full.is_dir() {
                continue;
            }
            fs::write(&full, "x").unwrap();
            files.insert(path);
        }
        for ignore_dir in ["", "dir/", "sub/"] {
            if rng.chance(1, 2) && (ignore_dir.is_empty() || root.join(ignore_dir).is_dir()) {
                let lines: Vec<&str> = (0..=rng.below(5)).map(|_| *rng.pick(&PATTERNS)).collect();
                fs::write(root.join(format!("{ignore_dir}.gitignore")), lines.join("\n")).unwrap();
            }
        }

        // Track some files, including ignored ones, so tracked paths must win over rules.
        for file in &files {
            if rng.chance(1, 3) {
                git(root, &["add", "-f", "--", file]);
            }
        }
        if rng.chance(1, 2) {
            git(root, &["update-index", "--index-version", if rng.chance(1, 2) { "4" } else { "3" }]);
        }

        let mut expected = BTreeSet::new();
        for args in [&["ls-files", "-z"][..], &["ls-files", "--others", "--exclude-standard", "-z"]] {
            let output = git(root, args);
            expected.extend(output.split('\0').filter(|s| !s.is_empty()).map(str::to_owned));
        }

        let mut index = Index::default();
        let options =
            Options { ignore_files: true, threads: 1 + rng.index(4), relevant: None, hash_later: false };
        index.refresh_with(root, &dir.path().join(".git/probe"), options).unwrap();
        let actual: BTreeSet<String> = index.entries().iter().map(|e| e.path.clone()).collect();
        assert_eq!(actual, expected);
    });
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git").args(args).current_dir(dir).output().expect("git runs");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn damaged_git_indexes_are_rejected_without_panic() {
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut bytes = vec![0; rng.index(300)];
        rng.fill(&mut bytes);
        if bytes.len() >= 12 {
            bytes[..4].copy_from_slice(b"DIRC");
            bytes[4..8].copy_from_slice(&(2 + rng.below(3) as u32).to_be_bytes());
        }
        let _ = tx0_index::git::parse_index(&bytes, 20);
    });
}
