//! Walking trees large enough that the walk is shared between threads: the result must be
//! the one a single thread finds, and the one a plain model of the ignore rules predicts,
//! whatever the number of threads and however the directories fall to them.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tx0_index::{Counts, Index, Options};
use tx0_testkit::{Rng, TempDir, for_each_seed};

/// A generated tree and the files a walk must list in it.
struct Tree {
    _dir: TempDir,
    root: PathBuf,
    probe: PathBuf,
    expected: BTreeSet<String>,
}

fn write(root: &Path, path: &str, content: &[u8]) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, content).unwrap();
}

/// Some hundreds of directories, several levels deep, with ignore files at the root and in
/// some directories. The rules the model knows: `*.tmp` is ignored except `keep.tmp`, any
/// directory named `gen` is ignored, and a directory's own `.gitignore` with `local.txt`
/// ignores that name in the directory and below.
fn generate(rng: &mut Rng) -> Tree {
    let dir = TempDir::new();
    let root = dir.path().join("repo");
    fs::create_dir(&root).unwrap();
    write(&root, ".gitignore", b"*.tmp\n!keep.tmp\ngen/\n");
    let mut expected = BTreeSet::from([".gitignore".to_owned()]);
    let mut dirs: Vec<(String, bool, bool)> = vec![(String::new(), false, false)];
    let target = 150 + rng.index(250);
    let mut i = 0;
    while dirs.len() < target {
        let (parent, parent_ignored, parent_local) = dirs[rng.index(dirs.len())].clone();
        let name = if rng.below(12) == 0 { "gen".to_owned() } else { format!("d{i}") };
        i += 1;
        let path = format!("{parent}{name}/");
        if dirs.iter().any(|d| d.0 == path) {
            continue;
        }
        let ignored = parent_ignored || name == "gen";
        let mut local = parent_local;
        if rng.below(8) == 0 {
            write(&root, &format!("{path}.gitignore"), b"local.txt\n");
            local = true;
            if !ignored {
                expected.insert(format!("{path}.gitignore"));
            }
        }
        fs::create_dir_all(root.join(&path)).unwrap();
        dirs.push((path, ignored, local));
    }
    for (path, ignored, local) in &dirs {
        for name in ["a.go", "b.tmp", "keep.tmp", "local.txt"] {
            if rng.below(3) == 0 {
                continue;
            }
            let file = format!("{path}{name}");
            write(&root, &file, file.as_bytes());
            let listed = !ignored && name != "b.tmp" && !(name == "local.txt" && *local);
            if listed {
                expected.insert(file);
            }
        }
    }
    let probe = dir.path().join("clock");
    Tree { _dir: dir, root, probe, expected }
}

fn listed(tree: &Tree, threads: usize) -> (Vec<String>, usize) {
    let counts = Counts::default();
    let mut index = Index::default();
    let options = Options { threads, ..Options::default() };
    let changes = index.refresh_counted(&tree.root, &tree.probe, options, Some(&counts)).unwrap();
    assert_eq!(changes.added.len(), index.entries().len());
    assert!(counts.reading().is_some(), "the listing is over");
    (index.entries().iter().map(|e| e.path.clone()).collect(), counts.listed())
}

#[test]
fn many_threads_list_what_one_thread_and_the_model_list() {
    for_each_seed(6, |seed| {
        let tree = generate(&mut Rng::new(seed));
        let expected: Vec<String> = tree.expected.iter().cloned().collect();
        let (alone, counted) = listed(&tree, 1);
        assert_eq!(alone, expected);
        assert_eq!(counted, expected.len(), "every listed file is counted once");
        for threads in [2, 8, 32] {
            let (shared, counted) = listed(&tree, threads);
            assert_eq!(shared, expected, "with {threads} threads");
            assert_eq!(counted, expected.len(), "with {threads} threads");
        }
    });
}

#[test]
fn a_tracked_file_in_an_ignored_directory_is_listed_by_every_thread() {
    if std::process::Command::new("git").arg("--version").output().is_err() {
        eprintln!("no git here; skipped");
        return;
    }
    let mut rng = Rng::new(7);
    let tree = generate(&mut rng);
    write(&tree.root, "deep/gen/forced.go", b"package forced");
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(&tree.root).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    git(&["init", "-q"]);
    git(&["add", "-f", "deep/gen/forced.go"]);
    for threads in [1, 8] {
        let (paths, _) = listed(&tree, threads);
        assert!(paths.iter().any(|p| p == "deep/gen/forced.go"), "with {threads} threads");
        let mut rest: Vec<String> = paths.into_iter().filter(|p| p != "deep/gen/forced.go").collect();
        rest.sort();
        assert_eq!(rest, tree.expected.iter().cloned().collect::<Vec<_>>(), "with {threads} threads");
    }
}

/// An unreadable directory deep in a large tree, found by one of many threads, is named and
/// left out; every other file is listed as the model says.
#[cfg(unix)]
#[test]
fn an_unreadable_directory_found_by_any_thread_is_named_and_left_out() {
    use std::os::unix::fs::PermissionsExt;
    let mut rng = Rng::new(11);
    let tree = generate(&mut rng);
    let closed = tree.root.join("zz/closed");
    fs::create_dir_all(&closed).unwrap();
    fs::write(closed.join("x.go"), b"x").unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    let readable = fs::read_dir(&closed).is_ok();
    let mut results = Vec::new();
    for threads in [1, 8, 32] {
        let mut index = Index::default();
        let options = Options { threads, ..Options::default() };
        let changes = index.refresh_with(&tree.root, &tree.probe, options);
        results.push((threads, changes, index));
    }
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    if readable {
        eprintln!("running with the right to read every directory; nothing to check");
        return;
    }
    let expected: Vec<String> = tree.expected.iter().cloned().collect();
    for (threads, changes, index) in results {
        let changes = changes.unwrap();
        let unreadable: Vec<&str> = changes.unreadable.iter().map(|(dir, _)| dir.as_str()).collect();
        assert_eq!(unreadable, ["zz/closed/"], "with {threads} threads");
        let listed: Vec<String> = index.entries().iter().map(|e| e.path.clone()).collect();
        assert_eq!(listed, expected, "with {threads} threads");
    }
}

#[test]
fn removing_every_file_of_a_large_tree_is_seen_by_many_threads() {
    let mut rng = Rng::new(3);
    let tree = generate(&mut rng);
    let mut index = Index::default();
    let options = Options { threads: 8, ..Options::default() };
    index.refresh_with(&tree.root, &tree.probe, options).unwrap();
    // Every listed file but the ignore files goes, and the next refresh sees exactly those as
    // removed, none as changed.
    let gone: Vec<&String> = tree.expected.iter().filter(|p| !p.ends_with(".gitignore")).collect();
    for path in &gone {
        fs::remove_file(tree.root.join(path)).unwrap();
    }
    let changes = index.refresh_with(&tree.root, &tree.probe, options).unwrap();
    assert_eq!(changes.removed.iter().collect::<Vec<_>>(), gone);
    assert!(changes.added.is_empty() && changes.modified.is_empty(), "{changes:?}");
    assert!(index.entries().iter().all(|e| e.path.ends_with(".gitignore")));
}

/// Every file on disk below the root, ignored or not, `/`-separated, without `.git`.
fn all_files(root: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in fs::read_dir(root.join(prefix)).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if name == ".git" {
            continue;
        }
        let path = format!("{prefix}{name}");
        if entry.file_type().unwrap().is_dir() {
            all_files(root, &format!("{path}/"), out);
        } else {
            out.push(path);
        }
    }
}

/// Asking for one path at a time gives what the walk gives for the whole tree, with and
/// without ignore files.
#[test]
fn a_scope_includes_exactly_the_files_the_walk_lists() {
    for_each_seed(4, |seed| {
        let tree = generate(&mut Rng::new(seed));
        let mut every = Vec::new();
        all_files(&tree.root, "", &mut every);
        for ignore_files in [true, false] {
            let options = Options { ignore_files, threads: 4, ..Options::default() };
            let mut index = Index::default();
            index.refresh_with(&tree.root, &tree.probe, options).unwrap();
            let listed: BTreeSet<&str> = index.entries().iter().map(|e| e.path.as_str()).collect();
            let mut scope = tx0_index::Scope::new(&tree.root, options);
            assert_eq!(scope.options().ignore_files, ignore_files);
            for path in &every {
                assert_eq!(
                    scope.includes(path, false),
                    listed.contains(path.as_str()),
                    "{path} ({ignore_files})"
                );
            }
            if !ignore_files {
                assert_eq!(listed.len(), every.len(), "without ignore files every file is listed");
            }
        }
        let mut scope = tx0_index::Scope::new(&tree.root, Options::default());
        for odd in [".git/config", "a//b.go", "", "d1/.git/x", "/abs.go"] {
            assert!(!scope.includes(odd, false), "{odd}");
        }
    });
}
