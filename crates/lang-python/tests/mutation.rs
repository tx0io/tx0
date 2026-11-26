//! Any input gives a valid, lossless tree in linear time. Inputs are valid programs with
//! random byte-level damage, and plain random bytes.

mod support;

use support::generate::Program;
use support::{ALPHABET, mutate};
use tx0_testkit::{Rng, for_each_seed};

/// Token lookups the parser may make per token. Lookahead is bounded, so the count is
/// linear in the number of tokens; the constant leaves room for deep unwinding at errors
/// and for the lines that are looked at twice, such as those starting with `match`.
const STEPS_PER_TOKEN: u64 = 64;

fn check_linear(text: &[u8]) {
    let (tree, steps) = tx0_python::parse_counting(text);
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
