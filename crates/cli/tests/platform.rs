//! The binary on the parts that differ between Linux, macOS and Windows: where the cache
//! goes without the usual variables, paths in every form a client sends (absolute,
//! backslashes, the verbatim prefix), files with CRLF line endings and byte order marks,
//! and watching a tree.

mod common;

use std::collections::BTreeSet;
use std::time::Duration;

use common::{Project, Run, json, str_at, u64_at};
use tx0_json::Value;

const GO_BAD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";

/// The rule, path, line and column of every finding of a JSON run.
fn findings(run: &Run) -> BTreeSet<(String, String, u64, u64)> {
    run.stdout
        .lines()
        .map(|line| {
            let f = json(line);
            (
                str_at(&f, "rule").to_owned(),
                str_at(&f, "path").to_owned(),
                u64_at(&f, "range.start_line"),
                u64_at(&f, "range.start_column"),
            )
        })
        .collect()
}

#[test]
fn line_endings_and_byte_order_marks_do_not_move_findings() {
    let project = Project::new();
    let crlf = GO_BAD.replace('\n', "\r\n");
    project.write("lf.go", GO_BAD);
    project.write("crlf.go", &crlf);
    project.write("bom.go", format!("\u{feff}{GO_BAD}"));
    project.write("bomcrlf.go", format!("\u{feff}{crlf}"));
    let run = project.tx0(&["check", "--format", "json"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    let expected: BTreeSet<(String, String, u64, u64)> = ["bom.go", "bomcrlf.go", "crlf.go", "lf.go"]
        .iter()
        .map(|p| ("tx0/go:self-assignment".to_owned(), (*p).to_owned(), 5, 2))
        .collect();
    assert_eq!(findings(&run), expected);
}

#[test]
fn files_named_in_every_form_are_checked_as_the_same_file() {
    let project = Project::new();
    // The configuration makes the directory above `src` the root.
    project.write("tx0.toml", "");
    project.write("src/main.go", GO_BAD);
    let root = project.root();
    let native = root.join("src").join("main.go");
    let mut forms = vec![
        "src/main.go".to_owned(),
        native.display().to_string(),
        root.join("src").join("..").join("src").join("main.go").display().to_string(),
    ];
    if cfg!(windows) {
        forms.push(r"src\main.go".to_owned());
        forms.push(native.display().to_string().replace('\\', "/"));
        forms.push(format!(r"\\?\{}", native.display()));
    }
    for form in forms {
        let run = project.tx0(&["check", "--format", "json", &form]);
        assert_eq!(run.code, Some(1), "{form}: {run:?}");
        let found = findings(&run);
        assert_eq!(found.len(), 1, "{form}: {found:?}");
        assert_eq!(found.iter().next().unwrap().1, "src/main.go", "{form}");
    }
}

/// The JSON a coding agent sends to a hook after it edited `path`.
fn edited(project: &Project, session: &str, path: &str) -> String {
    format!(
        r#"{{"session_id":"{session}","cwd":{},"hook_event_name":"PostToolUse","tool_name":"Edit","tool_input":{{"file_path":{}}}}}"#,
        Value::String(project.root().display().to_string()).to_json(),
        Value::String(path.to_owned()).to_json()
    )
}

#[test]
fn a_hook_finds_the_edited_file_in_every_form_of_its_path() {
    let project = Project::new();
    project.write("tx0.toml", "");
    project.write("src/main.go", GO_BAD);
    let native = project.root().join("src").join("main.go");
    let mut forms = vec!["src/main.go".to_owned(), native.display().to_string()];
    if cfg!(windows) {
        forms.push(r"src\main.go".to_owned());
        forms.push(native.display().to_string().replace('\\', "/"));
        forms.push(format!(r"\\?\{}", native.display()));
    }
    for (i, form) in forms.iter().enumerate() {
        let run = project.tx0_with_input(&["hook"], edited(&project, &format!("s{i}"), form).as_bytes());
        assert_eq!(run.code, Some(2), "{form}: {run:?}");
        assert!(run.stderr.contains("`x` is assigned to itself"), "{form}: {}", run.stderr);
        assert!(run.stderr.contains("src/main.go"), "{form}: {}", run.stderr);
    }
}

#[test]
fn without_home_the_cache_goes_to_the_profile_or_the_temporary_directory() {
    let project = Project::new();
    project.write("main.go", "package main\n\nfunc main() {}\n");
    let profile = project.outside("profile");
    std::fs::create_dir_all(&profile).unwrap();
    let run: Run = project
        .command()
        .arg("check")
        .env_remove("TX0_CACHE")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("HOME")
        .env("USERPROFILE", &profile)
        .output()
        .unwrap()
        .into();
    assert_eq!(run.code, Some(0), "{run:?}");
    let cache = if cfg!(target_os = "macos") { "Library/Caches/tx0" } else { ".cache/tx0" };
    assert!(profile.join(cache).join("roots").is_dir(), "{run:?}");

    // Without either, a directory in the temporary directory, never the checkout.
    let temp = project.outside("tmp");
    std::fs::create_dir_all(&temp).unwrap();
    let run: Run = project
        .command()
        .arg("check")
        .env_remove("TX0_CACHE")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .output()
        .unwrap()
        .into();
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(temp.join("tx0-cache").join("roots").is_dir(), "{run:?}");
    let in_tree: Vec<String> = std::fs::read_dir(project.root())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(in_tree, ["main.go"], "nothing is written into the tree");
}

#[test]
fn watch_follows_adds_edits_and_removals() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::sync::mpsc;

    let project = Project::new();
    project.write("src/a.go", "package a\n");
    let mut child = project.command().arg("watch").stdout(Stdio::piped()).spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if send.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let mut seen = Vec::new();
    let mut wait_for = |wanted: &str| {
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while !seen.iter().any(|l: &String| l == wanted) {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let line = lines
                .recv_timeout(left)
                .unwrap_or_else(|e| panic!("no `{wanted}` from watch ({e}); saw {seen:?}"));
            seen.push(line);
        }
    };
    wait_for("watching 1 file in 2 directories");
    project.write("src/b.go", "package a\n");
    wait_for("A src/b.go");
    project.write("src/a.go", "package a\n\nvar x = 1\n");
    wait_for("M src/a.go");
    std::fs::remove_file(project.root().join("src/b.go")).unwrap();
    wait_for("D src/b.go");
    // A new directory is watched as well.
    project.write("lib/c.go", "package lib\n");
    wait_for("A lib/c.go");
    project.write("lib/c.go", "package lib\n\nvar y = 2\n");
    wait_for("M lib/c.go");
    child.kill().unwrap();
    let _ = child.wait();
}

/// Whether every line of `text` ends with CRLF.
fn all_crlf(text: &str) -> bool {
    text.split_inclusive('\n').all(|line| line.ends_with("\r\n"))
}

/// Checkouts on Windows often have CRLF line endings, and some editors write a byte order
/// mark: a fix changes what it fixes and keeps both.
#[test]
fn fixes_keep_crlf_line_endings_and_byte_order_marks() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    let go_crlf = go.replace('\n', "\r\n");
    project.write("p.go", &go_crlf);
    project.write("a.c", "\u{feff}long f(void) {\r\n  return 10l;\r\n}\r\n");
    let run = project.tx0(&["fix"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(run.stdout, "fixed 1 in a.c\nfixed 1 in p.go\n2 fixes applied in 2 files\n");
    let fixed = project.read("p.go");
    assert_eq!(fixed, go_crlf.replace("\t\tbreak\r\n", ""));
    assert!(all_crlf(&fixed), "{fixed:?}");
    assert_eq!(project.read("a.c"), "\u{feff}long f(void) {\r\n  return 10L;\r\n}\r\n");
    assert_eq!(project.tx0(&["fix"]).stdout, "0 fixes applied in 0 files\n");
}
