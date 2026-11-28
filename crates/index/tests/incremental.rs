#![allow(clippy::cast_possible_truncation)]

use std::fs;
use std::process::Command;

use tx0_index::{Index, Options, Scope};
use tx0_testkit::{Rng, TempDir, for_each_seed};

const DIRS: [&str; 5] = ["", "src/", "build/", "src/gen/", "docs/"];
const NAMES: [&str; 5] = ["a.go", "b.log", "c.txt", "keep.log", "d"];
const PATTERNS: [&str; 8] =
    ["*.log", "!keep.log", "build/", "gen/", "/d", "*.txt", "!src/c.txt", "src/**/a.go"];

fn listing(index: &Index) -> Vec<(String, tx0_fingerprint::Fingerprint)> {
    index.entries().iter().map(|e| (e.path.clone(), e.content)).collect()
}

/// Keeping an index current from the paths that changed gives the same entries as a full
/// refresh, with ignore rules and tracked files in play.
#[test]
fn refreshing_changed_paths_equals_a_full_refresh() {
    let has_git = Command::new("git").arg("--version").output().is_ok();
    for_each_seed(80, |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let root = dir.path().join("repo");
        fs::create_dir(&root).unwrap();
        let probe = dir.path().join("probe");
        let patterns: Vec<&str> = (0..=rng.below(5)).map(|_| *rng.pick(&PATTERNS)).collect();
        fs::write(root.join(".gitignore"), patterns.join("\n")).unwrap();
        let write = |rng: &mut Rng, path: &str| {
            let full = root.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, vec![b'x'; rng.index(4)]).unwrap();
        };
        for _ in 0..rng.below(10) {
            let path = format!("{}{}", rng.pick(&DIRS), rng.pick(&NAMES));
            write(&mut rng, &path);
        }
        if has_git && rng.chance(1, 2) {
            let git = |args: &[&str]| Command::new("git").args(args).current_dir(&root).output().unwrap();
            git(&["init", "-q"]);
            git(&["add", "-f", "--", "."]);
        }

        let options = Options { ignore_files: true, threads: 2, relevant: None, hash_later: false };
        let mut incremental = Index::default();
        incremental.refresh_with(&root, &probe, options).unwrap();
        let mut scope = Scope::new(&root, options);
        for _ in 0..20 {
            let mut changed = Vec::new();
            for _ in 0..=rng.below(4) {
                let path = format!("{}{}", rng.pick(&DIRS), rng.pick(&NAMES));
                if rng.chance(1, 3) {
                    let _ = fs::remove_file(root.join(&path));
                } else {
                    write(&mut rng, &path);
                }
                changed.push(path);
            }
            incremental.refresh_paths(&mut scope, &changed).unwrap();
            let mut full = Index::default();
            full.refresh_with(&root, &probe, options).unwrap();
            assert_eq!(listing(&incremental), listing(&full));

            // Entries made for named files alone are those a full refresh lists for them.
            let named: Vec<String> =
                (0..=rng.below(6)).map(|_| format!("{}{}", rng.pick(&DIRS), rng.pick(&NAMES))).collect();
            let alone = Index::entries_of(&mut Scope::new(&root, options), &named).unwrap();
            let expected: Vec<_> = listing(&full).into_iter().filter(|(p, _)| named.contains(p)).collect();
            assert_eq!(alone.iter().map(|e| (e.path.clone(), e.content)).collect::<Vec<_>>(), expected);
        }
    });
}
