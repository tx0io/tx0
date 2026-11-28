//! Any input gives a valid, lossless tree in linear time. Inputs are valid programs with
//! random byte-level damage, prefixes of them, and plain random bytes.

mod support;

use support::generate::Program;
use tx0_testkit::{Rng, for_each_seed};

/// Token lookups the parser may make per token, its scans ahead included. Lookahead is
/// bounded and scans jump over brackets and template arguments, so the count is linear in
/// the number of tokens; the constant leaves room for deep unwinding at errors.
const STEPS_PER_TOKEN: u64 = 64;

/// Bytes that matter to the lexer and parser, so that mutations hit interesting cases.
const ALPHABET: &[u8] =
    b"(){}[];,.:=<>-+*/&|^!~?#%\"'\\\n \t_ax09ifclasstemplateR8uL\xff\x00\x1a\xe2\x80\xa8";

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
                    "class ",
                    "template <",
                    "<",
                    ">",
                    ">>",
                    "::",
                    "{",
                    "}",
                    "(",
                    ")",
                    "\n",
                    "\n#if X\n",
                    "\n#else\n",
                    "\n#endif\n",
                    "\n#define F(x) x\n",
                    "\\\n",
                    "/*",
                    "\"",
                    "R\"x(",
                    "'",
                    "operator",
                    "[[",
                    "[&](",
                    "...",
                    "requires ",
                    "typename ",
                    "namespace ",
                ]);
                text.splice(at..at, piece.bytes());
            }
        }
    }
}

fn check_linear(text: &[u8]) {
    let (tree, steps) = tx0_cpp::parse_counting(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    let tokens = tree.tokens().len() as u64;
    assert!(steps <= STEPS_PER_TOKEN * tokens, "{steps} steps for {tokens} tokens");
}

#[test]
fn mutated_programs_keep_every_invariant() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut text = Program::random(seed).render(seed).into_bytes();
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
    for_each_seed(200, |seed| {
        let mut rng = Rng::new(seed);
        let text = Program::random(seed).render(seed).into_bytes();
        for _ in 0..32 {
            check_linear(&text[..rng.index(text.len() + 1)]);
        }
    });
}

/// Every file of a corpus, when one is named, mutated a few times.
#[test]
#[ignore = "needs TX0_CPP_CORPUS"]
fn mutated_corpus_keeps_every_invariant() {
    for root in support::corpus::roots("TX0_CPP_CORPUS") {
        for (index, path) in support::corpus::sources(&root, true).iter().enumerate() {
            let Ok(original) = std::fs::read(path) else { continue };
            check_linear(&original);
            let mut rng = Rng::new(index as u64);
            for _ in 0..4 {
                let mut text = original.clone();
                mutate(&mut rng, &mut text);
                check_linear(&text);
            }
        }
    }
}
