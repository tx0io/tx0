//! What the index makes of the parts of a file system that differ between systems: symbolic
//! links, names that are not UTF-8, long paths, names that differ only in case, separators
//! and directories that cannot be read. Each test runs on Linux, macOS and Windows; where a
//! system cannot create the situation (a symbolic link without the privilege on Windows, a
//! name the file system refuses), the test says so and checks what it can.

use std::fs;
use std::path::{Path, PathBuf};

use tx0_index::{Index, Options, Scope, metadata_fingerprint};
use tx0_testkit::TempDir;

struct Fixture {
    _dir: TempDir,
    root: PathBuf,
    probe: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = TempDir::new();
        let root = dir.path().join("repo");
        fs::create_dir(&root).unwrap();
        let probe = dir.path().join("clock");
        Self { _dir: dir, root, probe }
    }

    fn write(&self, path: &str, content: &[u8]) {
        let full = self.root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }

    fn paths(index: &Index) -> Vec<&str> {
        index.entries().iter().map(|e| e.path.as_str()).collect()
    }
}

/// Makes a symbolic link, or returns false where the system does not let this process make
/// one (Windows without developer mode or the privilege).
fn link(target: &Path, link: &Path, is_dir: bool) -> bool {
    #[cfg(unix)]
    {
        let _ = is_dir;
        std::os::unix::fs::symlink(target, link).unwrap();
        true
    }
    #[cfg(windows)]
    {
        let made = if is_dir {
            std::os::windows::fs::symlink_dir(target, link)
        } else {
            std::os::windows::fs::symlink_file(target, link)
        };
        match made {
            Ok(()) => true,
            Err(error) => {
                eprintln!("no symbolic links on this system ({error}); checking without them");
                false
            }
        }
    }
}

#[test]
fn symbolic_links_are_not_files_of_the_tree_and_loops_end() {
    let fx = Fixture::new();
    fx.write("src/a.go", b"package a");
    fx.write("outside/secret.go", b"package secret");
    fs::create_dir_all(fx.root.join("loop")).unwrap();
    let made = link(&fx.root.join("src/a.go"), &fx.root.join("alias.go"), false)
        && link(&fx.root.join("src"), &fx.root.join("src-alias"), true)
        // A link back up: following it would never end.
        && link(&fx.root, &fx.root.join("loop/up"), true);
    let mut index = Index::default();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    // Only real files are listed, once, under their own names.
    assert_eq!(changes.added, ["outside/secret.go", "src/a.go"]);
    assert_eq!(Fixture::paths(&index), ["outside/secret.go", "src/a.go"]);
    if !made {
        return;
    }
    // Looking at single paths agrees with the walk.
    let mut scope = Scope::new(&fx.root, Options::default());
    let named = ["alias.go".to_owned(), "src/a.go".to_owned()];
    let entries = Index::entries_of(&mut scope, &named).unwrap();
    let listed: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(listed, ["src/a.go"], "a link is not a file of the tree");
    // A file replaced by a link to it is gone from the tree.
    fs::remove_file(fx.root.join("outside/secret.go")).unwrap();
    assert!(link(&fx.root.join("src/a.go"), &fx.root.join("outside/secret.go"), false));
    let changes = index.refresh_paths(&mut scope, &["outside/secret.go".to_owned()]).unwrap();
    assert_eq!(changes.removed, ["outside/secret.go"]);
    assert_eq!(Fixture::paths(&index), ["src/a.go"]);
}

/// Creates a file whose name is not valid Unicode, or returns `None` where the file system
/// refuses such names (as macOS does).
fn non_unicode_file(dir: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    let name = {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::OsStr::from_bytes(b"bad-\xff.go").to_owned()
    };
    #[cfg(windows)]
    let name = {
        use std::os::windows::ffi::OsStringExt;
        // An unpaired surrogate: NTFS takes it, but it is not Unicode.
        std::ffi::OsString::from_wide(&[
            u16::from(b'b'),
            0xD800,
            u16::from(b'.'),
            u16::from(b'g'),
            u16::from(b'o'),
        ])
    };
    let path = dir.join(name);
    match fs::write(&path, b"package bad") {
        Ok(()) => Some(path),
        Err(error) => {
            eprintln!("the file system refuses names that are not Unicode ({error})");
            None
        }
    }
}

#[test]
fn names_that_are_not_unicode_are_skipped_and_reported() {
    let fx = Fixture::new();
    fx.write("ok.go", b"package ok");
    fx.write("sub/ok.go", b"package sub");
    let made = non_unicode_file(&fx.root.join("sub"));
    let mut index = Index::default();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(changes.added, ["ok.go", "sub/ok.go"]);
    if made.is_some() {
        assert_eq!(changes.skipped.len(), 1, "{:?}", changes.skipped);
        let skipped = &changes.skipped[0];
        assert!(skipped.starts_with("sub/b"), "reported with its directory: {skipped}");
        assert!(skipped.contains("\u{FFFD}.go"), "{skipped}");
    } else {
        assert!(changes.skipped.is_empty());
    }
    // Skipped files do not come back as changes.
    let again = index.refresh(&fx.root, &fx.probe).unwrap();
    assert!(again.is_empty(), "{again:?}");
}

#[test]
fn paths_longer_than_the_old_windows_limit_are_indexed_with_slashes() {
    let fx = Fixture::new();
    // Well over 260 characters below the root, the limit of paths without the verbatim prefix.
    let segment = "a-directory-with-a-long-name-0123456789";
    let dirs: Vec<String> = (0..9).map(|i| format!("{segment}-{i}")).collect();
    let relative = format!("{}/deep.go", dirs.join("/"));
    assert!(relative.len() > 300);
    fx.write(&relative, b"package deep");
    let mut index = Index::default();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(changes.added, std::slice::from_ref(&relative));
    assert!(!changes.added[0].contains('\\'), "separators are / on every system");

    // Single paths reach it too, and a change of it is seen.
    let mut scope = Scope::new(&fx.root, Options::default());
    fx.write(&relative, b"package deeper");
    let changes = index.refresh_paths(&mut scope, std::slice::from_ref(&relative)).unwrap();
    assert_eq!(changes.modified, std::slice::from_ref(&relative));
    let entries = Index::entries_of(&mut scope, std::slice::from_ref(&relative)).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].content, index.get(&relative).unwrap().content);
}

#[test]
fn a_rename_that_only_changes_case_is_a_remove_and_an_add() {
    let fx = Fixture::new();
    fx.write("dir/Main.go", b"package main");
    let mut index = Index::default();
    index.refresh(&fx.root, &fx.probe).unwrap();
    // On case-insensitive file systems (macOS, Windows) this is the same file under a new
    // spelling; the index must still follow the spelling the directory shows.
    fs::rename(fx.root.join("dir/Main.go"), fx.root.join("dir/main.go")).unwrap();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(changes.removed, ["dir/Main.go"]);
    assert_eq!(changes.added, ["dir/main.go"]);
    assert_eq!(Fixture::paths(&index), ["dir/main.go"]);
}

#[test]
fn line_endings_and_byte_order_marks_are_content() {
    let fx = Fixture::new();
    fx.write("a.go", b"package a\n");
    let mut index = Index::default();
    index.refresh(&fx.root, &fx.probe).unwrap();
    let lf = index.get("a.go").unwrap().content;
    // A checkout that converts line endings, or an editor that adds a BOM, changes the file.
    for content in [&b"package a\r\n"[..], b"\xEF\xBB\xBFpackage a\n"] {
        fx.write("a.go", content);
        let mut scope = Scope::new(&fx.root, Options::default());
        let changes = index.refresh_paths(&mut scope, &["a.go".to_owned()]).unwrap();
        assert_eq!(changes.modified, ["a.go"], "{content:?}");
        assert_ne!(index.get("a.go").unwrap().content, lf);
    }
}

#[test]
fn directories_and_ignored_files_are_not_entries_of_single_paths() {
    let fx = Fixture::new();
    fx.write(".gitignore", b"build/\n*.log\n");
    fx.write("build/out.go", b"package out");
    fx.write("debug.log", b"x");
    fx.write("src/a.go", b"package a");
    let mut scope = Scope::new(&fx.root, Options::default());
    let named: Vec<String> = ["src", "build/out.go", "debug.log", "missing.go", "src/a.go"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let entries = Index::entries_of(&mut scope, &named).unwrap();
    let listed: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(listed, ["src/a.go"]);
    // The walk agrees.
    let mut index = Index::default();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(changes.added, [".gitignore", "src/a.go"]);
}

/// Takes away the right to list `dir` and returns what gives it back, or `None` where that
/// is not possible (as root). On Windows an access control entry denies this user the
/// listing, as for another user's or a protected directory.
#[cfg_attr(windows, expect(clippy::unnecessary_wraps, reason = "only Unix can have nothing to check"))]
fn deny(dir: &Path) -> Option<Box<dyn FnOnce()>> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o000)).unwrap();
        let undo = {
            let dir = dir.to_owned();
            move || fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap()
        };
        if fs::read_dir(dir).is_ok() {
            undo();
            eprintln!("running with the right to read every directory; nothing to check");
            return None;
        }
        Some(Box::new(undo))
    }
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").unwrap();
        let icacls = |args: &[&str]| {
            let out = std::process::Command::new("icacls").arg(dir).args(args).output().unwrap();
            assert!(out.status.success(), "icacls {args:?}: {}", String::from_utf8_lossy(&out.stdout));
        };
        icacls(&["/deny", &format!("{user}:(OI)(CI)(RX)")]);
        assert!(fs::read_dir(dir).is_err(), "the listing is denied");
        let dir = dir.to_owned();
        Some(Box::new(move || {
            let out =
                std::process::Command::new("icacls").arg(&dir).args(["/remove:d", &user]).output().unwrap();
            assert!(out.status.success());
        }))
    }
}

/// A directory below the root that cannot be listed is left out with everything below it
/// and named with the reason; the rest is indexed, and it comes back once it can be listed.
/// The root itself must be readable.
#[test]
fn a_directory_that_cannot_be_listed_is_left_out_and_named() {
    let fx = Fixture::new();
    fx.write("open/a.go", b"package a");
    fx.write("closed/b.go", b"package b");
    fx.write("closed/deep/c.go", b"package c");
    let mut index = Index::default();
    index.refresh(&fx.root, &fx.probe).unwrap();
    let Some(allow) = deny(&fx.root.join("closed")) else { return };
    let mut scope = Scope::new(&fx.root, Options::default());
    let single = index.clone().refresh_paths(&mut scope, &["closed/b.go".to_owned()]);
    let changes = index.refresh(&fx.root, &fx.probe);
    let named = Index::entries_of(&mut scope, &["closed/b.go".to_owned(), "open/a.go".to_owned()]);
    let root_denied = deny(&fx.root).map(|undo| {
        let result = Index::default().refresh(&fx.root, &fx.probe);
        undo();
        result
    });
    allow();
    let changes = changes.unwrap();
    assert_eq!(changes.unreadable.len(), 1, "{changes:?}");
    assert_eq!(changes.unreadable[0].0, "closed/");
    assert!(!changes.unreadable[0].1.is_empty());
    assert_eq!(changes.removed, ["closed/b.go", "closed/deep/c.go"], "nothing below it is kept");
    assert_eq!(Fixture::paths(&index), ["open/a.go"]);
    // Single paths below it are not files of the tree either, and fail nothing.
    assert_eq!(single.unwrap().removed, ["closed/b.go"]);
    let named: Vec<String> = named.unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(named, ["open/a.go"]);
    if let Some(result) = root_denied {
        assert!(result.is_err(), "an unreadable root is an error");
    }

    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert!(changes.unreadable.is_empty());
    assert_eq!(changes.added, ["closed/b.go", "closed/deep/c.go"]);
}

#[test]
fn hard_links_are_files_under_each_of_their_names() {
    let fx = Fixture::new();
    fx.write("a.go", b"package a");
    fs::create_dir_all(fx.root.join("sub")).unwrap();
    fs::hard_link(fx.root.join("a.go"), fx.root.join("sub/b.go")).unwrap();
    let mut index = Index::default();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(changes.added, ["a.go", "sub/b.go"]);
    assert_eq!(index.get("a.go").unwrap().content, index.get("sub/b.go").unwrap().content);
    // A write through one name changes both.
    fs::write(fx.root.join("sub/b.go"), b"package b").unwrap();
    let mut scope = Scope::new(&fx.root, Options::default());
    let changes = index.refresh_paths(&mut scope, &["a.go".to_owned(), "sub/b.go".to_owned()]).unwrap();
    assert_eq!(changes.modified, ["a.go", "sub/b.go"]);
}

/// A junction is the Windows link to a directory that needs no privilege; like a symbolic
/// link it is not followed, so a junction to an ancestor does not loop.
#[cfg(windows)]
#[test]
fn junctions_are_not_followed() {
    let fx = Fixture::new();
    fx.write("src/a.go", b"package a");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(fx.root.join("up"))
        .arg(&fx.root)
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let mut index = Index::default();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(changes.added, ["src/a.go"]);
}

/// Makes `path` unreadable for this process and returns what undoes it, or `None` where
/// that is not possible (as root, who reads everything). On Unix the permissions are taken
/// away; on Windows another handle holds the file open without sharing, as editors,
/// antivirus programs and sync clients do.
#[cfg_attr(windows, expect(clippy::unnecessary_wraps, reason = "only Unix can have nothing to check"))]
fn lock(path: &Path) -> Option<Box<dyn FnOnce()>> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(path).is_ok() {
            fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
            eprintln!("running with the right to read every file; nothing to check");
            return None;
        }
        let path = path.to_owned();
        Some(Box::new(move || fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
        assert!(fs::read(path).is_err(), "a file opened without sharing cannot be read");
        Some(Box::new(move || drop(held)))
    }
}

/// A file that cannot be read does not fail the refresh: it is recorded by its metadata, so
/// its reader finds out why, and it is read again once it can be.
#[test]
fn a_file_that_cannot_be_read_is_recorded_by_its_metadata_and_read_again_later() {
    let fx = Fixture::new();
    fx.write("a.go", b"package a");
    fx.write("locked.go", b"package locked");
    let mut index = Index::default();
    index.refresh(&fx.root, &fx.probe).unwrap();
    let readable = index.get("locked.go").unwrap().content;

    fx.write("locked.go", b"package locked // changed");
    let Some(unlock) = lock(&fx.root.join("locked.go")) else { return };
    let changes = index.refresh(&fx.root, &fx.probe);
    let mut scope = Scope::new(&fx.root, Options::default());
    let named = Index::entries_of(&mut scope, &["locked.go".to_owned()]);
    let paths = index.clone().refresh_paths(&mut scope, &["locked.go".to_owned()]);
    unlock();
    let changes = changes.unwrap();
    assert_eq!(changes.modified, ["locked.go"]);
    let entry = index.get("locked.go").unwrap().clone();
    assert_eq!(entry.content, metadata_fingerprint("locked.go", &entry.stat));
    assert_ne!(entry.content, readable);
    let named = named.unwrap();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].content, metadata_fingerprint("locked.go", &named[0].stat));
    assert!(paths.unwrap().modified.is_empty(), "already recorded by its metadata");

    // Readable again, with nothing else changed: the next refresh reads it, and so does a
    // refresh of the single path.
    let mut single = index.clone();
    let changes = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(changes.modified, ["locked.go"]);
    let fresh = index.get("locked.go").unwrap().content;
    assert_eq!(fresh, tx0_index::fingerprint_file(&fx.root.join("locked.go")).unwrap());
    let changes = single.refresh_paths(&mut scope, &["locked.go".to_owned()]).unwrap();
    assert_eq!(changes.modified, ["locked.go"]);
    assert_eq!(single.get("locked.go").unwrap().content, fresh);
}
