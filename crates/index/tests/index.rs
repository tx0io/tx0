#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use tx0_fingerprint::Fingerprint;
use tx0_index::{CONTENT_DOMAIN, Changes, DecodeError, Index, Options, metadata_fingerprint};
use tx0_testkit::{Rng, TempDir, check, for_each_seed};

struct Fixture {
    _dir: TempDir,
    root: std::path::PathBuf,
    probe: std::path::PathBuf,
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

    fn refresh(&self, index: &mut Index) -> Changes {
        index.refresh(&self.root, &self.probe).unwrap()
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// Lets the file system clock move past the last write, so entries become trusted.
fn settle() {
    thread::sleep(Duration::from_millis(30));
}

#[test]
fn detects_added_modified_removed() {
    let fx = Fixture::new();
    fx.write("a.txt", b"a");
    fx.write("src/b.rs", b"b");
    fx.write(".git/HEAD", b"ignored");
    let mut index = Index::default();
    let first = fx.refresh(&mut index);
    assert_eq!(first.added, names(&["a.txt", "src/b.rs"]));

    fx.write("src/b.rs", b"changed");
    fx.write("c.txt", b"c");
    fs::remove_file(fx.root.join("a.txt")).unwrap();
    let second = fx.refresh(&mut index);
    assert_eq!(second.added, names(&["c.txt"]));
    assert_eq!(second.modified, names(&["src/b.rs"]));
    assert_eq!(second.removed, names(&["a.txt"]));
}

#[test]
fn unchanged_files_are_not_read() {
    let fx = Fixture::new();
    for i in 0..50 {
        fx.write(&format!("f{i}"), b"content");
    }
    settle();
    let mut index = Index::default();
    fx.refresh(&mut index);
    settle();
    let again = fx.refresh(&mut index);
    assert!(again.is_empty());
    assert_eq!(again.unchanged, 50);
    assert_eq!(again.read, 0);
}

#[test]
fn same_size_rewrite_in_the_same_tick_is_detected() {
    let fx = Fixture::new();
    fx.write("f", b"aaaa");
    let mut index = Index::default();
    fx.refresh(&mut index);
    fx.write("f", b"bbbb");
    assert_eq!(fx.refresh(&mut index).modified, names(&["f"]));
}

fn only_go(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "go")
}

fn reading_only_go() -> Options {
    Options { relevant: Some(only_go), ..Options::default() }
}

/// Files whose content does not matter are told apart by their metadata, without reading
/// them, once their metadata has settled; files that matter are read as always.
#[test]
fn files_that_do_not_matter_are_not_read() {
    let fx = Fixture::new();
    fx.write("a.go", b"package a");
    fx.write("logo.png", b"not read");
    settle();
    let mut index = Index::default();
    let first = index.refresh_with(&fx.root, &fx.probe, reading_only_go()).unwrap();
    assert_eq!(first.added, names(&["a.go", "logo.png"]));
    assert_eq!(first.read, 1);
    let png = index.get("logo.png").unwrap();
    assert_eq!(png.content, metadata_fingerprint("logo.png", &png.stat));
    assert_ne!(
        index.get("a.go").unwrap().content,
        metadata_fingerprint("a.go", &index.get("a.go").unwrap().stat)
    );

    settle();
    fx.write("logo.png", b"changed, longer");
    settle();
    let second = index.refresh_with(&fx.root, &fx.probe, reading_only_go()).unwrap();
    assert_eq!(second.modified, names(&["logo.png"]));
    assert_eq!(second.read, 0);

    // The same index refreshed with every file mattering reads the file it had not read.
    let third = index.refresh(&fx.root, &fx.probe).unwrap();
    assert_eq!(third.read, 1);
    let png = index.get("logo.png").unwrap();
    assert_ne!(png.content, metadata_fingerprint("logo.png", &png.stat));
}

/// A file changed in the same clock tick as the scan that saw it is read, whether or not
/// it matters, so that a rewrite that keeps its metadata is not missed.
#[test]
fn recent_files_are_read_even_if_they_do_not_matter() {
    let fx = Fixture::new();
    fx.write("notes.txt", b"aaaa");
    let mut index = Index::default();
    index.refresh_with(&fx.root, &fx.probe, reading_only_go()).unwrap();
    fx.write("notes.txt", b"bbbb");
    let changes = index.refresh_with(&fx.root, &fx.probe, reading_only_go()).unwrap();
    assert_eq!(changes.modified, names(&["notes.txt"]));
}

#[test]
fn rewrite_with_equal_content_is_not_a_change() {
    let fx = Fixture::new();
    fx.write("f", b"same");
    let mut index = Index::default();
    fx.refresh(&mut index);
    settle();
    fx.write("f", b"same");
    let changes = fx.refresh(&mut index);
    assert!(changes.is_empty());
    assert_eq!(changes.read, 1);
}

#[test]
fn order_is_bytewise_on_full_paths() {
    let fx = Fixture::new();
    fx.write("a/b", b"1");
    fx.write("a.txt", b"2");
    fx.write("a-b", b"3");
    let mut index = Index::default();
    let changes = fx.refresh(&mut index);
    assert_eq!(changes.added, names(&["a-b", "a.txt", "a/b"]));
}

#[test]
fn encoding_round_trips_and_rejects_damage() {
    let fx = Fixture::new();
    fx.write("x", b"1");
    fx.write("y/z", b"2");
    let mut index = Index::default();
    fx.refresh(&mut index);
    let bytes = index.encode();
    assert_eq!(Index::decode(&bytes).unwrap(), index);

    let mut damaged = bytes.clone();
    damaged[20] ^= 1;
    assert_eq!(Index::decode(&damaged), Err(DecodeError::Checksum));
    assert_eq!(Index::decode(&bytes[..10]), Err(DecodeError::Truncated));
    assert_eq!(Index::decode(&[0; 64]), Err(DecodeError::NotAnIndex));
}

#[test]
fn damaged_encodings_are_rejected() {
    let fx = Fixture::new();
    for (path, content) in [("a", "1"), ("b/c", "22"), ("b/d.txt", "")] {
        fx.write(path, content.as_bytes());
    }
    let mut index = Index::default();
    fx.refresh(&mut index);
    let bytes = index.encode();
    check("damaged_index", 2_000, |g| {
        let mut damaged = bytes.clone();
        let i = g.index(damaged.len());
        match g.below(3) {
            0 => damaged[i] ^= 1 << g.below(8),
            1 => damaged.truncate(i),
            _ => {
                damaged.remove(i);
            }
        }
        assert!(Index::decode(&damaged).is_err());
    });
}

#[test]
fn decoding_random_bytes_never_panics() {
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut bytes = vec![0; rng.index(200)];
        rng.fill(&mut bytes);
        if rng.chance(1, 2) && bytes.len() >= 8 {
            bytes[..4].copy_from_slice(b"TX0I");
            bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        }
        let _ = Index::decode(&bytes);
    });
}

/// Random file operations against a model of the tree, with refreshes, persistence and
/// immediate same-size rewrites in between. Every refresh must report exactly the
/// difference between the model before and after.
#[test]
fn matches_a_model_under_random_operations() {
    const DIRS: [&str; 4] = ["", "d1/", "d1.x/", "d1/d2/"];
    for_each_seed(40, |seed| {
        let mut rng = Rng::new(seed);
        let fx = Fixture::new();
        // `f` and `F` are one file where names ignore case, as by default on macOS and
        // Windows; the model has two.
        fx.write("case", b"");
        let files: &[&str] =
            if fx.root.join("CASE").exists() { &["f", "f.txt", "g"] } else { &["f", "f.txt", "g", "F"] };
        fs::remove_file(fx.root.join("case")).unwrap();
        let mut model: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut seen = model.clone();
        let mut index = Index::default();
        for _ in 0..25 {
            for _ in 0..rng.below(5) {
                let path = format!("{}{}", rng.pick(&DIRS), rng.pick(files));
                match rng.below(4) {
                    0 if model.contains_key(&path) => {
                        fs::remove_file(fx.root.join(&path)).unwrap();
                        model.remove(&path);
                    }
                    1 if model.contains_key(&path) => {
                        // Same size, new content, no time for the clock to move.
                        let mut content = model[&path].clone();
                        if let Some(byte) = content.first_mut() {
                            *byte = byte.wrapping_add(1);
                        }
                        fx.write(&path, &content);
                        model.insert(path, content);
                    }
                    _ => {
                        let content = vec![b'a' + rng.below(3) as u8; rng.index(4)];
                        fx.write(&path, &content);
                        model.insert(path, content);
                    }
                }
            }
            if rng.chance(1, 4) {
                index = Index::decode(&index.encode()).unwrap();
            }
            let changes = fx.refresh(&mut index);
            let added: Vec<String> = model.keys().filter(|p| !seen.contains_key(*p)).cloned().collect();
            let removed: Vec<String> = seen.keys().filter(|p| !model.contains_key(*p)).cloned().collect();
            let modified: Vec<String> = model
                .iter()
                .filter(|(p, c)| seen.get(*p).is_some_and(|old| old != *c))
                .map(|(p, _)| p.clone())
                .collect();
            assert_eq!(changes.added, added);
            assert_eq!(changes.removed, removed);
            assert_eq!(changes.modified, modified);
            for (path, content) in &model {
                assert_eq!(index.get(path).unwrap().content, Fingerprint::of_bytes(CONTENT_DOMAIN, content));
            }
            assert_eq!(index.entries().len(), model.len());
            seen = model.clone();
        }
    });
}

#[test]
fn probe_outside_root_is_not_indexed() {
    let fx = Fixture::new();
    let mut index = Index::default();
    fx.refresh(&mut index);
    assert!(index.entries().is_empty());
    assert!(Path::new(&fx.probe).exists());
}

/// Refreshes that run at the same time and count their progress in the same counts, as two
/// commands of one process do, must each read all of their own files.
#[test]
fn refreshes_sharing_counts_read_all_their_files() {
    let trees: Vec<Fixture> = (0..2).map(|_| Fixture::new()).collect();
    for tree in &trees {
        for i in 0..400 {
            tree.write(&format!("src/f{i:03}.go"), format!("package p // {i}\n").as_bytes());
        }
    }
    let counts = tx0_index::Counts::default();
    let options = Options { threads: 4, ..reading_only_go() };
    for _ in 0..20 {
        thread::scope(|scope| {
            for tree in &trees {
                let counts = &counts;
                scope.spawn(move || {
                    let mut index = Index::default();
                    let changes =
                        index.refresh_counted(&tree.root, &tree.probe, options, Some(counts)).unwrap();
                    assert_eq!(index.entries().len(), 400, "{changes:?}");
                    assert!(
                        index.entries().iter().all(|e| e.content != metadata_fingerprint(&e.path, &e.stat))
                    );
                });
            }
        });
    }
}

/// The progress of the reading counts every file read, whether one thread or many read them.
#[test]
fn reading_progress_counts_files_read_on_one_thread_and_on_many() {
    for threads in [1, 4] {
        let fx = Fixture::new();
        for i in 0..20 {
            fx.write(&format!("f{i}.go"), format!("package p // {i}\n").as_bytes());
        }
        let counts = tx0_index::Counts::default();
        let mut index = Index::default();
        let options = Options { threads, ..Options::default() };
        index.refresh_counted(&fx.root, &fx.probe, options, Some(&counts)).unwrap();
        assert_eq!(counts.reading(), Some((20, 20)), "with {threads} threads");
    }
}

/// With `hash_later`, a refresh that must read many files leaves them to the caller: they
/// carry their metadata fingerprint until the caller records what it read. A refresh that
/// must read only a few reads them itself.
#[test]
fn files_left_to_the_caller_are_recorded_once_and_few_are_read_at_once() {
    let fx = Fixture::new();
    let count = 1100; // more than a refresh reads itself
    for i in 0..count {
        fx.write(&format!("src/f{i:04}.go"), format!("package p // {i}\n").as_bytes());
    }
    let options = Options { hash_later: true, threads: 4, ..reading_only_go() };
    let mut index = Index::default();
    let changes = index.refresh_with(&fx.root, &fx.probe, options).unwrap();
    assert_eq!(changes.added.len(), count);
    assert_eq!(changes.read, 0, "nothing was read by the refresh");
    assert!(index.entries().iter().all(|e| e.content == metadata_fingerprint(&e.path, &e.stat)));

    let path = "src/f0007.go";
    let real = tx0_index::fingerprint_file(&fx.root.join(path)).unwrap();
    assert!(index.record_content(path, real), "the first record changes the entry");
    assert_eq!(index.get(path).unwrap().content, real);
    assert!(!index.record_content(path, real), "recorded already");
    assert!(!index.record_content(path, Fingerprint::of("other", &1u8)), "no longer a metadata entry");
    assert!(!index.record_content("src/missing.go", real));

    // Record the rest; then a single changed file is read by the refresh itself.
    for entry in index.entries().to_vec() {
        index.record_content(&entry.path, tx0_index::fingerprint_file(&fx.root.join(&entry.path)).unwrap());
    }
    settle();
    fx.write("src/f0100.go", b"package p // changed\n");
    let changes = index.refresh_with(&fx.root, &fx.probe, options).unwrap();
    assert_eq!(changes.modified, ["src/f0100.go"]);
    assert!(changes.read >= 1, "the changed file is read here");
    let entry = index.get("src/f0100.go").unwrap();
    assert_eq!(entry.content, tx0_index::fingerprint_file(&fx.root.join("src/f0100.go")).unwrap());
}

#[test]
fn decode_errors_say_what_is_wrong() {
    let texts: Vec<String> = [
        DecodeError::Truncated,
        DecodeError::NotAnIndex,
        DecodeError::UnknownFormat(9),
        DecodeError::Checksum,
        DecodeError::Malformed,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        texts,
        [
            "index is truncated",
            "not an index file",
            "unknown index format 9",
            "index checksum does not match",
            "index entries are malformed"
        ]
    );
}
