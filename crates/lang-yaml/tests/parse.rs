//! The tree of each construct, any input giving a valid lossless tree in linear time, and
//! real files from outside the repository.
//!
//! ```text
//! TX0_YAML_CORPUS=/path cargo test --release -p tx0-yaml --test parse -- --ignored --nocapture
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxTree};
use tx0_testkit::{Rng, for_each_seed};
use tx0_yaml::kind::*;

fn check(text: &[u8]) -> SyntaxTree {
    let (tree, steps) = tx0_yaml::parse_counting(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    let tokens = tree.tokens().len() as u64;
    assert!(steps <= 64 * tokens + 64, "{steps} steps for {tokens} tokens");
    tree
}

fn clean(text: &str) -> SyntaxTree {
    let tree = check(text.as_bytes());
    assert!(
        tree.errors().is_empty() && !tree.nodes().iter().any(|n| n.kind == SyntaxKind::ERROR),
        "{}\n{text}",
        tree.dump()
    );
    tree
}

/// The keys of a block mapping, in order.
fn keys(mapping: SyntaxNode<'_>) -> Vec<String> {
    mapping
        .children()
        .filter(|n| n.kind() == MAPPING_ENTRY)
        .filter_map(|e| e.child(KEY))
        .map(|k| String::from_utf8_lossy(k.text()).trim().to_owned())
        .collect()
}

const WORKFLOW: &str = r#"name: CI
on:
  push:
    branches: [main, "release/*"]
  pull_request:
permissions: {contents: read}
jobs:
  test:
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [ubuntu-latest, windows-latest]
    steps:
      - uses: actions/checkout@v4
      - name: Run
        run: |
          echo "a: b"
          # not a comment
            indented
        env:
          A: 1
      - run: >-
          folded
          text
      - &step
        name: anchored
      - *step
"#;

#[test]
fn block_and_flow_collections() {
    let tree = clean(WORKFLOW);
    let document = tree.root().child(DOCUMENT).unwrap();
    let top = document.child(BLOCK_MAPPING).unwrap();
    assert_eq!(keys(top), ["name", "on", "permissions", "jobs"]);
    let scalars: Vec<String> = tree
        .root()
        .descendants()
        .filter(|n| n.kind() == SCALAR)
        .map(|n| String::from_utf8_lossy(n.text()).into_owned())
        .collect();
    assert!(scalars.iter().any(|s| s.starts_with('|') && s.contains("indented")), "{scalars:?}");
    assert!(scalars.iter().any(|s| s.starts_with(">-") && s.ends_with("text")));
    assert!(tree.root().descendants().any(|n| n.kind() == FLOW_MAPPING));
    assert!(tree.root().descendants().any(|n| n.kind() == ALIAS_NODE));
}

#[test]
fn documents_scalars_and_compact_sequences() {
    let text = "%YAML 1.2\n---\na: 1\nlist:\n- x\n- y: 2\n  z: 3\nmulti: this is\n  one scalar\n'q': \"two\n  lines\"\n? complex\n: value\n...\n--- |\n  literal\n---\n- - nested\n  - again\n- {a: [1, 2], b: {c: d}}\n";
    let tree = clean(text);
    let documents: Vec<_> = tree.root().children().filter(|n| n.kind() == DOCUMENT).collect();
    assert_eq!(documents.len(), 3);
    let first = documents[0].child(BLOCK_MAPPING).unwrap();
    assert_eq!(keys(first), ["a", "list", "multi", "'q'", "complex"]);
    let multi = first.children().nth(2).unwrap().child(VALUE).unwrap();
    assert_eq!(multi.child(SCALAR).unwrap().child_tokens().count(), 2);
}

#[test]
fn errors_are_kept_beside_what_parses() {
    let tree = check(b"a: [1, 2\nb: c\n  d: e\n");
    assert!(!tree.errors().is_empty());
}

const ALPHABET: &[u8] = b"-:?,[]{}&*!|>'\"#%. \n\tab1";

#[test]
fn mutated_files_keep_every_invariant() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut text = WORKFLOW.as_bytes().to_vec();
        for _ in 0..=rng.below(6) {
            let at = rng.index(text.len() + 1);
            match rng.below(4) {
                0 => text.insert(at, *rng.pick(ALPHABET)),
                1 if at < text.len() => text[at] = u8::try_from(rng.below(256)).unwrap(),
                2 => {
                    let end = (at + rng.index(16)).min(text.len());
                    text.drain(at..end);
                }
                _ => text.truncate(at),
            }
        }
        check(&text);
    });
}

#[test]
fn random_bytes_keep_every_invariant() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let len = rng.index(300);
        let text: Vec<u8> = (0..len).map(|_| *rng.pick(ALPHABET)).collect();
        check(&text);
    });
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    let text = "[".repeat(100_000);
    let tree = check(text.as_bytes());
    assert!(!tree.errors().is_empty());
    let mut text = String::new();
    for i in 0..2000 {
        text.push_str(&" ".repeat(i));
        text.push_str("- a\n");
    }
    check(text.as_bytes());
}

fn yaml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            yaml_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "yml" || e == "yaml") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs TX0_YAML_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_YAML_CORPUS").expect("TX0_YAML_CORPUS names directories");
    let mut files = Vec::new();
    for root in roots.split(':') {
        yaml_files(Path::new(root), &mut files);
    }
    let texts: Vec<(PathBuf, Vec<u8>)> =
        files.into_iter().filter_map(|p| fs::read(&p).ok().map(|t| (p, t))).collect();
    let (mut bytes, mut with_errors, mut templated, mut error_nodes, mut nodes) = (0, 0, 0, 0, 0);
    for (path, text) in &texts {
        let tree = check(text);
        bytes += text.len();
        nodes += tree.nodes().len();
        error_nodes += tree.nodes().iter().filter(|n| n.kind == SyntaxKind::ERROR).count();
        if let Some(error) = tree.errors().first() {
            // Templates of Helm and similar tools are not YAML until rendered.
            if text.windows(2).any(|w| w == b"{{" || w == b"{%") {
                templated += 1;
            } else {
                with_errors += 1;
                if std::env::var_os("TX0_SHOW").is_some() {
                    println!("{}: {error}", path.display());
                }
            }
        }
    }
    let start = Instant::now();
    for _ in 0..3 {
        for (_, text) in &texts {
            std::hint::black_box(tx0_yaml::parse(text));
        }
    }
    let seconds = start.elapsed().as_secs_f64() / 3.0;
    #[allow(clippy::cast_precision_loss)]
    let speed = bytes as f64 / 1e6 / seconds;
    println!(
        "{} files, {} MB, {with_errors} with errors (and {templated} templates), {error_nodes} of {nodes} nodes are errors, {speed:.0} MB/s",
        texts.len(),
        bytes / 1_000_000
    );
}
