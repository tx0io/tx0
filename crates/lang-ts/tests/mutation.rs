//! Any input gives a valid, lossless tree in linear time. Inputs are valid programs with
//! random byte-level damage, and plain random bytes, in every dialect.

mod support;

use support::generate::Program;
use tx0_testkit::{Rng, for_each_seed};
use tx0_ts::Dialect;

/// Token lookups the parser may make per token, over all rounds of relexing. Lookahead is
/// bounded and speculation remembered, so the count is linear in the number of tokens; the
/// constant leaves room for relexing and for deep unwinding at errors.
const STEPS_PER_TOKEN: u64 = 128;

/// Bytes that matter to the lexer and parser, so that mutations hit interesting cases.
const ALPHABET: &[u8] = b"(){}[];,.:=<>-+*/&|^!~?@#\"'`$\\\n \t_ax09ifunctionclass\xff\x00\xe2\x80\xa8";

const DIALECTS: [Dialect; 4] = [Dialect::TYPESCRIPT, Dialect::TSX, Dialect::JAVASCRIPT, Dialect::DECLARATION];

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
                let piece =
                    *rng.pick(&["function ", "{", "}", "(", ")", "\n", "<", ">", "/", "`", "${", "/*", "=>"]);
                text.splice(at..at, piece.bytes());
            }
        }
    }
}

fn check_linear(text: &[u8], dialect: Dialect) {
    let (tree, steps) = tx0_ts::parse_counting(text, dialect);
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
        let dialect = *rng.pick(&DIALECTS);
        let generated = if dialect.typescript { dialect } else { Dialect::JAVASCRIPT };
        let mut text = Program::random(seed, generated).render(seed).into_bytes();
        mutate(&mut rng, &mut text);
        check_linear(&text, dialect);
    });
}

#[test]
fn random_bytes_keep_every_invariant() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let dialect = *rng.pick(&DIALECTS);
        let len = rng.index(512);
        let text: Vec<u8> =
            (0..len)
                .map(|_| {
                    if rng.chance(1, 2) { *rng.pick(ALPHABET) } else { u8::try_from(rng.below(256)).unwrap() }
                })
                .collect();
        check_linear(&text, dialect);
    });
}

/// A prefix of a program is what an editor sees while the program is being typed.
#[test]
fn prefixes_keep_every_invariant() {
    for_each_seed(200, |seed| {
        let mut rng = Rng::new(seed);
        let dialect = *rng.pick(&DIALECTS[..3]);
        let text = Program::random(seed, dialect).render(seed).into_bytes();
        for _ in 0..32 {
            check_linear(&text[..rng.index(text.len() + 1)], dialect);
        }
    });
}
