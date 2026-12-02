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

/// The rule, path, line and column of every finding of a JSON run; notes are left out.
fn findings(run: &Run) -> BTreeSet<(String, String, u64, u64)> {
    run.stdout
        .lines()
        .map(json)
        .filter(|f| f.get("rule").is_some())
        .map(|f| {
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
    // Both fixes are of rules outside tier default, so unsafe.
    let run = project.tx0(&["fix", "--unsafe"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(run.stdout, "fixed 1 in a.c\nfixed 1 in p.go\n2 fixes applied in 2 files\n");
    let fixed = project.read("p.go");
    assert_eq!(fixed, go_crlf.replace("\t\tbreak\r\n", ""));
    assert!(all_crlf(&fixed), "{fixed:?}");
    assert_eq!(project.read("a.c"), "\u{feff}long f(void) {\r\n  return 10L;\r\n}\r\n");
    assert_eq!(project.tx0(&["fix", "--unsafe"]).stdout, "0 fixes applied in 0 files\n");
}

/// Makes `path` unreadable for the binary and returns what undoes it, or `None` where that
/// is not possible (as root, who reads everything). On Unix the permissions are taken away;
/// on Windows this process holds the file open without sharing, as editors, antivirus
/// programs and sync clients do.
#[cfg_attr(windows, expect(clippy::unnecessary_wraps, reason = "only Unix can have nothing to check"))]
fn lock(path: &std::path::Path) -> Option<Box<dyn FnOnce()>> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(path).is_ok() {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
            eprintln!("running with the right to read every file; nothing to check");
            return None;
        }
        let path = path.to_owned();
        Some(Box::new(move || {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }))
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // A file that looks unchanged comes from the cache without being read. Taking the
        // permissions changes its metadata on Unix; here a new time does.
        let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(2)).unwrap();
        drop(file);
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
        Some(Box::new(move || drop(held)))
    }
}

/// A file that cannot be read is skipped and said once, in every format; it does not fail
/// the check, does not change its exit code, keeps no findings from before, and is checked
/// again once it can be read.
#[test]
fn a_file_that_cannot_be_read_is_skipped_and_said_once() {
    let project = Project::new();
    project.write("a.go", GO_BAD);
    project.write("locked.go", GO_BAD.replace("main", "locked"));
    let before = project.tx0(&["check", "--format", "json"]);
    assert_eq!(findings(&before).len(), 2, "{before:?}");

    let Some(unlock) = lock(&project.root().join("locked.go")) else { return };
    let human = project.tx0(&["check"]);
    let again = project.tx0(&["check"]);
    let machine = project.tx0(&["check", "--format", "json"]);
    let sarif = project.tx0(&["check", "--format", "sarif"]);
    let agent = project.tx0(&["check", "--format", "agent"]);
    project.write("a.go", "package main\n\nfunc main() {}\n");
    let clean = project.tx0(&["check"]);
    let hook = project.tx0_with_input(&["hook"], edited(&project, "s", "locked.go").as_bytes());
    unlock();

    assert_eq!(human.code, Some(1), "the finding in a.go decides: {human:?}");
    assert_eq!(human.stderr.matches("could not read locked.go: ").count(), 1, "{}", human.stderr);
    assert!(human.stderr.contains(", skipped"), "{}", human.stderr);
    assert!(!human.stdout.contains("locked.go"), "no finding of it is kept: {}", human.stdout);
    assert_eq!((again.code, again.stderr.as_str()), (human.code, human.stderr.as_str()), "said on every run");

    assert_eq!(machine.code, Some(1), "{machine:?}");
    let lines: Vec<Value> = machine.stdout.lines().map(json).collect();
    let notes: Vec<&Value> = lines.iter().filter(|l| l.get("note").is_some()).collect();
    assert_eq!(notes.len(), 1, "{}", machine.stdout);
    assert_eq!(str_at(notes[0], "path"), "locked.go");
    assert!(str_at(notes[0], "note").starts_with("could not read locked.go: "));
    let paths: Vec<&str> =
        lines.iter().filter(|l| l.get("rule").is_some()).map(|l| str_at(l, "path")).collect();
    assert_eq!(paths, ["a.go"]);

    let doc = json(&sarif.stdout);
    let note = str_at(&doc, "runs.0.invocations.0.toolExecutionNotifications.0.message.text");
    assert!(note.starts_with("could not read locked.go: "), "{note}");
    assert_eq!(common::array_at(&doc, "runs.0.results").len(), 1);

    assert!(agent.stdout.contains("note: could not read locked.go: "), "{}", agent.stdout);
    assert_eq!(clean.code, Some(0), "a file that cannot be read does not fail the check: {clean:?}");

    assert_eq!(hook.code, Some(0), "{hook:?}");
    assert!(hook.stdout.contains("note: could not read locked.go: "), "told to the agent: {hook:?}");

    // Readable again: checked again, with its finding.
    let after = project.tx0(&["check", "--format", "json"]);
    let paths: Vec<String> = findings(&after).into_iter().map(|f| f.1).collect();
    assert_eq!(paths, ["locked.go"], "{after:?}");
}

/// Takes away the right to list `dir` and returns what gives it back, or `None` where that
/// is not possible (as root). On Windows an access control entry denies this user the
/// listing, as for another user's or a protected directory.
#[cfg_attr(windows, expect(clippy::unnecessary_wraps, reason = "only Unix can have nothing to check"))]
fn deny(dir: &std::path::Path) -> Option<Box<dyn FnOnce()>> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o000)).unwrap();
        let undo = {
            let dir = dir.to_owned();
            move || std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap()
        };
        if std::fs::read_dir(dir).is_ok() {
            undo();
            eprintln!("running with the right to read every directory; nothing to check");
            return None;
        }
        Some(Box::new(undo))
    }
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").unwrap();
        let run = |args: &[&str]| {
            let out = std::process::Command::new("icacls").arg(dir).args(args).output().unwrap();
            assert!(out.status.success(), "icacls {args:?}: {}", String::from_utf8_lossy(&out.stdout));
        };
        run(&["/deny", &format!("{user}:(OI)(CI)(RX)")]);
        let dir = dir.to_owned();
        Some(Box::new(move || {
            let out =
                std::process::Command::new("icacls").arg(&dir).args(["/remove:d", &user]).output().unwrap();
            assert!(out.status.success());
        }))
    }
}

/// A directory that cannot be listed is left out with what is below it and said once per
/// run in every format, without changing the exit code; it is checked again once it can be
/// listed. The root itself must be readable.
#[test]
fn a_directory_that_cannot_be_listed_is_skipped_and_said_once() {
    let project = Project::new();
    project.write("main.go", "package main\n\nfunc main() {}\n");
    project.write("closed/b.go", GO_BAD.replace("main", "b"));
    assert_eq!(findings(&project.tx0(&["check", "--format", "json"])).len(), 1);

    let Some(allow) = deny(&project.root().join("closed")) else { return };
    let human = project.tx0(&["check"]);
    let again = project.tx0(&["check"]);
    let machine = project.tx0(&["check", "--format", "json"]);
    let status = project.tx0(&["status"]);
    allow();

    assert_eq!(human.code, Some(0), "nothing below it is kept, and it fails nothing: {human:?}");
    assert_eq!(human.stderr.matches("could not read closed/: ").count(), 1, "{}", human.stderr);
    assert_eq!((again.code, again.stderr.as_str()), (human.code, human.stderr.as_str()), "said on every run");
    let notes: Vec<Value> = machine.stdout.lines().map(json).filter(|l| l.get("note").is_some()).collect();
    assert_eq!(notes.len(), 1, "{}", machine.stdout);
    assert_eq!(str_at(&notes[0], "path"), "closed/");
    assert!(findings(&machine).is_empty(), "{}", machine.stdout);
    assert!(status.stdout.contains("? closed/ (could not read: "), "{}", status.stdout);

    let after = project.tx0(&["check", "--format", "json"]);
    assert_eq!(findings(&after).len(), 1, "checked again once it can be listed: {after:?}");
}

#[cfg(unix)]
#[test]
fn a_root_that_cannot_be_listed_is_an_error() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    let Some(allow) = deny(&project.root()) else { return };
    let run: Run = project
        .command()
        .arg("check")
        .arg(project.root())
        .current_dir(project.outside(""))
        .output()
        .unwrap()
        .into();
    allow();
    assert_eq!(run.code, Some(3), "{run:?}");
}
