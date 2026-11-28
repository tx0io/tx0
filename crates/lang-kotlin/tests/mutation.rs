//! Any input gives a valid, lossless tree in linear time. Inputs are the snapshot programs
//! with random byte-level damage, their prefixes, and plain random bytes.

mod support;

use std::fs;
use std::path::Path;

use tx0_testkit::{Rng, for_each_seed};

/// Token lookups the parser may make per token, its scans ahead included. Lookahead is
/// bounded and scans jump over brackets, so the count is linear in the number of tokens;
/// the constant leaves room for deep unwinding at errors.
const STEPS_PER_TOKEN: u64 = 64;

/// Bytes that matter to the lexer and parser, so that mutations hit interesting cases.
const ALPHABET: &[u8] = b"(){}[];,.:=<>-+*/&|!?@$\"'`\\\n \t_ax09ifunvalwhen\xff\x00\xe2\x80\xa8";

/// The snapshot inputs, as programs to damage.
fn programs() -> Vec<Vec<u8>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .expect("read the snapshot directory")
        .map(|entry| entry.expect("read an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "kt" || e == "kts"))
        .collect();
    paths.sort();
    paths.iter().map(|path| fs::read(path).expect("read a snapshot")).collect()
}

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
                let piece = *rng.pick(&[
                    "class ", "{", "}", "(", ")", "\n", "<", ">", "\"", "\"\"\"", "${", "$", "/*", "->",
                    "when ", "fun ", "val ", "@", "l@", "`", "?.", "!!", "::", "get() ", "by ",
                ]);
                text.splice(at..at, piece.bytes());
            }
        }
    }
}

fn check_linear(text: &[u8]) {
    let (tree, steps) = tx0_kotlin::parse_counting(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    let tokens = tree.tokens().len() as u64;
    assert!(steps <= STEPS_PER_TOKEN * tokens, "{steps} steps for {tokens} tokens");
}

#[test]
fn mutated_programs_keep_every_invariant() {
    let programs = programs();
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut text = rng.pick(&programs).clone();
        mutate(&mut rng, &mut text);
        check_linear(&text);
    });
}

#[test]
fn random_bytes_keep_every_invariant() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let len = rng.index(512);
        let text: Vec<u8> =
            (0..len)
                .map(|_| {
                    if rng.chance(1, 2) { *rng.pick(ALPHABET) } else { u8::try_from(rng.below(256)).unwrap() }
                })
                .collect();
        check_linear(&text);
    });
}

/// A prefix of a program is what an editor sees while the program is being typed.
#[test]
fn prefixes_keep_every_invariant() {
    let programs = programs();
    for_each_seed(200, |seed| {
        let mut rng = Rng::new(seed);
        let text = rng.pick(&programs).clone();
        for _ in 0..32 {
            check_linear(&text[..rng.index(text.len() + 1)]);
        }
    });
}
