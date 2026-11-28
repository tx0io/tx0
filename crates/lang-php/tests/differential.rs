//! Agreement with PHP on generated programs: PHP accepts every program the generator
//! makes, and of damaged programs it rejects exactly those that get errors here. Skipped
//! when no PHP of version 8.3 or later can be run (see `support::php`).

mod support;

use support::generate::{Program, Tok};
use support::php::{Verdict, verdicts_on};
use tx0_testkit::{Rng, TempDir, for_each_seed};

/// The seeds a generated test runs, honoring `TX0_CASES` and `TX0_SEED`. PHP checks all
/// cases of a test in one batch, so the cases cannot run one by one.
fn seeds(default_cases: u64) -> Vec<u64> {
    let mut seeds = Vec::new();
    for_each_seed(default_cases, |seed| seeds.push(seed));
    seeds
}

/// Damages a program in ways that keep it close to valid: a token removed, doubled or
/// swapped with the next, or a common token inserted.
fn damage(rng: &mut Rng, program: &mut Program) {
    const INSERTED: [&str; 16] =
        ["(", ")", "{", "}", ";", ",", "=", "=>", "->", "::", "?", ":", "function", "fn", "match", "$x"];
    let item = rng.index(program.items.len());
    let tokens = &mut program.items[item];
    let texts: Vec<usize> = (0..tokens.len()).filter(|&i| matches!(tokens[i], Tok::Text(_))).collect();
    if texts.is_empty() {
        return;
    }
    let at = *rng.pick(&texts);
    match rng.below(4) {
        0 => {
            tokens.remove(at);
        }
        1 => tokens.insert(at, tokens[at].clone()),
        2 if at + 1 < tokens.len() => tokens.swap(at, at + 1),
        _ => tokens.insert(at, Tok::Text((*rng.pick(&INSERTED)).to_owned())),
    }
}

#[test]
fn php_accepts_every_generated_program() {
    let scratch = TempDir::new();
    let seeds = seeds(300);
    let sources: Vec<Vec<u8>> =
        seeds.iter().map(|&seed| Program::random(seed).render(seed).into_bytes()).collect();
    let Some(verdicts) = verdicts_on(&sources, scratch.path()) else {
        println!("skipped: no PHP 8.3 or later");
        return;
    };
    for ((seed, source), verdict) in seeds.iter().zip(&sources).zip(&verdicts) {
        assert_eq!(verdict, &Verdict::Accept, "TX0_SEED={seed}:\n{}", String::from_utf8_lossy(source));
    }
}

#[test]
fn damaged_programs_get_errors_when_php_rejects_them() {
    let scratch = TempDir::new();
    let seeds = seeds(1_000);
    let sources: Vec<Vec<u8>> = seeds
        .iter()
        .map(|&seed| {
            let mut program = Program::random(seed);
            damage(&mut Rng::new(seed), &mut program);
            program.render(seed).into_bytes()
        })
        .collect();
    let Some(verdicts) = verdicts_on(&sources, scratch.path()) else {
        println!("skipped: no PHP 8.3 or later");
        return;
    };
    let mut disagreements = Vec::new();
    for ((seed, source), verdict) in seeds.iter().zip(&sources).zip(&verdicts) {
        let tree = support::check(source);
        let ours = tree.errors().first();
        match (verdict, ours) {
            (Verdict::Accept, None) | (Verdict::Reject(_), Some(_)) | (Verdict::Skip(_), _) => {}
            (Verdict::Accept, Some(error)) => {
                disagreements.push(format!("TX0_SEED={seed}: PHP accepts, here {error}"));
            }
            (Verdict::Reject(message), None) => {
                disagreements.push(format!("TX0_SEED={seed}: PHP rejects: {message}"));
            }
        }
    }
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));
}
