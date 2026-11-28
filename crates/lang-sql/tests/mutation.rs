//! Any input gives a valid, lossless tree in linear time, in every dialect. Inputs are the
//! snapshot files with random byte-level damage, and plain random bytes.

use std::fs;
use std::path::Path;

use tx0_sql::Dialect;
use tx0_testkit::{Rng, for_each_seed};

/// Token lookups the parser may make per token. Lookahead is bounded, so the count is
/// linear in the number of tokens; the constant leaves room for unwinding at errors.
const STEPS_PER_TOKEN: u64 = 96;

/// Bytes that matter to the lexer and parser, so that mutations hit interesting cases.
const ALPHABET: &[u8] = b"()[]{};,.:=<>-+*/&|^!~@#$?%\"'`\n \t\\_ax09\xff\x00";

const WORDS: &[&str] = &[
    "BEGIN ",
    "END ",
    "IF ",
    "THEN ",
    "SELECT ",
    "FROM ",
    "(",
    ")",
    "\nGO\n",
    "\n/\n",
    "$$",
    "CASE ",
    "LOOP ",
    "DECLARE ",
    "'",
    "/*",
    "\nDELIMITER $$\n",
    "WHEN ",
    "AS ",
    "q'[",
    "$if ",
    "COPY t FROM stdin;\n",
];

fn mutate(rng: &mut Rng, text: &mut Vec<u8>) {
    for _ in 0..=rng.below(4) {
        let at = rng.index(text.len() + 1);
        let random_byte = |rng: &mut Rng| {
            if rng.chance(1, 4) { u8::try_from(rng.below(256)).unwrap() } else { *rng.pick(ALPHABET) }
        };
        match rng.below(6) {
            0 => text.insert(at, random_byte(rng)),
            1 if at < text.len() => text[at] = random_byte(rng),
            2 => {
                let end = (at + rng.index(16)).min(text.len());
                text.drain(at..end);
            }
            3 => {
                let end = (at + rng.index(32)).min(text.len());
                let copy = text[at..end].to_vec();
                let to = rng.index(text.len() + 1);
                text.splice(to..to, copy);
            }
            4 => text.truncate(at),
            _ => {
                let word = *rng.pick(WORDS);
                text.splice(at..at, word.bytes());
            }
        }
    }
}

fn check_linear(text: &[u8], dialect: Dialect) {
    let (tree, steps) = tx0_sql::parse_counting(text, dialect);
    if let Err(error) = tree.validate() {
        panic!("invalid tree in {dialect:?}: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input in {dialect:?}");
    let tokens = tree.tokens().len() as u64;
    assert!(steps <= STEPS_PER_TOKEN * tokens + 64, "{steps} steps for {tokens} tokens in {dialect:?}");
}

fn samples() -> Vec<Vec<u8>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .expect("read the snapshots")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "sql"))
        .collect();
    paths.sort();
    paths.iter().map(|p| fs::read(p).expect("read a snapshot")).collect()
}

#[test]
fn mutated_scripts_keep_every_invariant() {
    let samples = samples();
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut text = rng.pick(&samples).clone();
        mutate(&mut rng, &mut text);
        let dialect = *rng.pick(&Dialect::ALL);
        check_linear(&text, dialect);
    });
}

#[test]
fn random_bytes_keep_every_invariant() {
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let len = rng.index(512);
        let text: Vec<u8> =
            (0..len)
                .map(|_| {
                    if rng.chance(1, 2) { *rng.pick(ALPHABET) } else { u8::try_from(rng.below(256)).unwrap() }
                })
                .collect();
        for dialect in Dialect::ALL {
            check_linear(&text, dialect);
        }
    });
}

/// A prefix of a script is what an editor sees while the script is being typed.
#[test]
fn every_prefix_keeps_every_invariant() {
    for text in samples() {
        for end in (0..text.len()).step_by(7) {
            for dialect in Dialect::ALL {
                check_linear(&text[..end], dialect);
            }
        }
    }
}
