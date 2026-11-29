#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;

use tx0_fingerprint::Fingerprint;
use tx0_index::Tree;
use tx0_testkit::{Rng, for_each_seed};

type Files = BTreeMap<String, u8>;

fn tree(files: &Files) -> Tree {
    Tree::from_sorted(files.iter().map(|(p, c)| (p.as_str(), Fingerprint::of("content", c))))
}

fn random_files(rng: &mut Rng) -> Files {
    const DIRS: [&str; 6] = ["", "a/", "a.b/", "a/b/", "c/", "c/d/e/"];
    const NAMES: [&str; 4] = ["x", "x.y", "z", "a-"];
    (0..rng.below(20))
        .map(|_| (format!("{}{}", rng.pick(&DIRS), rng.pick(&NAMES)), rng.below(3) as u8))
        .collect()
}

fn naive_diff(a: &Files, b: &Files) -> Vec<String> {
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    keys.into_iter().filter(|p| a.get(*p) != b.get(*p)).cloned().collect()
}

#[test]
fn diff_matches_naive_diff() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let a = random_files(&mut rng);
        let mut b = a.clone();
        for _ in 0..rng.below(4) {
            let mut extra = random_files(&mut rng);
            if rng.chance(1, 2) {
                b.append(&mut extra);
            } else if let Some(key) = b.keys().nth(rng.index(b.len().max(1))).cloned() {
                b.remove(&key);
            }
        }
        let (ta, tb) = (tree(&a), tree(&b));
        assert_eq!(ta.diff(&tb).paths, naive_diff(&a, &b));
        assert_eq!(ta.root() == tb.root(), a == b);
    });
}

#[test]
fn equal_subtrees_are_not_entered() {
    let mut files = Files::new();
    for d in 0..30 {
        for f in 0..30 {
            files.insert(format!("d{d:02}/f{f:02}"), 0);
        }
    }
    let before = tree(&files);
    files.insert("d17/f05".into(), 1);
    let after = tree(&files);
    let diff = before.diff(&after);
    assert_eq!(diff.paths, ["d17/f05"]);
    assert_eq!(diff.visited, 2, "root and d17 only");
}

#[test]
fn lookup_by_path() {
    let mut files = Files::new();
    files.insert("src/lib.rs".into(), 1);
    files.insert("src/x/y.rs".into(), 2);
    let t = tree(&files);
    assert_eq!(t.get(""), Some(t.root()));
    assert_eq!(t.get("src/lib.rs"), Some(Fingerprint::of("content", &1u8)));
    assert!(t.get("src/x").is_some());
    assert!(t.get("src/lib.rs/z").is_none());
    assert!(t.get("missing").is_none());

    let mut moved = files.clone();
    moved.insert("other/z".into(), 9);
    assert_eq!(tree(&moved).get("src"), t.get("src"), "unrelated changes keep the fingerprint of src");
}

#[test]
fn file_and_directory_with_one_name_differ() {
    let mut a = Files::new();
    a.insert("n".into(), 0);
    let mut b = Files::new();
    b.insert("n/m".into(), 0);
    assert_ne!(tree(&a).root(), tree(&b).root());
    assert_eq!(tree(&a).diff(&tree(&b)).paths, ["n", "n/m"]);
}

#[test]
fn the_root_alone_is_the_root_of_the_tree() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let files = random_files(&mut rng);
        let listed: Vec<(&str, Fingerprint)> =
            files.iter().map(|(p, c)| (p.as_str(), Fingerprint::of("content", c))).collect();
        assert_eq!(Tree::root_of_sorted(&listed), tree(&files).root());
    });
}
