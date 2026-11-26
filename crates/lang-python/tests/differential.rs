//! Agreement with `CPython` on generated programs: `CPython` accepts every program the
//! generator makes, and of damaged programs it rejects exactly those that get errors
//! here. Skipped when no `python3` of version 3.14 or later is installed.

mod support;

use support::generate::{Program, Tok};
use support::python::{self, Verdict, verdicts_on};
use tx0_testkit::{Rng, TempDir, for_each_seed};

/// The seeds a generated test runs, honoring `TX0_CASES` and `TX0_SEED`. `CPython` checks
/// all cases of a test in one batch, so the cases cannot run one by one.
fn seeds(default_cases: u64) -> Vec<u64> {
    let mut seeds = Vec::new();
    for_each_seed(default_cases, |seed| seeds.push(seed));
    seeds
}

/// Damages a program in ways that keep it close to valid: a token removed, doubled or
/// swapped with the next, or a common token inserted.
fn damage(rng: &mut Rng, program: &mut Program) {
    const INSERTED: [&str; 16] =
        ["(", ")", ":", ",", "=", "*", "**", "not", "lambda", "yield", "if", "else", "for", "in", "as", "."];
    let item = rng.index(program.items.len());
    let tokens = &mut program.items[item];
    let texts: Vec<usize> = (0..tokens.len()).filter(|&i| matches!(tokens[i], Tok::Text(_))).collect();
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
fn cpython_accepts_every_generated_program() {
    let scratch = TempDir::new();
    let seeds = seeds(300);
    let sources: Vec<Vec<u8>> =
        seeds.iter().map(|&seed| Program::random(seed).render(seed).into_bytes()).collect();
    let Some(verdicts) = verdicts_on(&sources, scratch.path()) else {
        println!("skipped: no python3 of version 3.14 or later");
        return;
    };
    for ((seed, source), verdict) in seeds.iter().zip(&sources).zip(&verdicts) {
        assert_eq!(verdict, &Verdict::Accept, "TX0_SEED={seed}:\n{}", String::from_utf8_lossy(source));
    }
}

#[test]
fn damaged_programs_get_errors_when_cpython_rejects_them() {
    agree(|seed| {
        let mut program = Program::random(seed);
        damage(&mut Rng::new(seed), &mut program);
        program.render(seed).into_bytes()
    });
}

#[test]
fn mutated_programs_get_errors_when_cpython_rejects_them() {
    agree(|seed| {
        let mut text = Program::random(seed).render(seed).into_bytes();
        support::mutate(&mut Rng::new(seed), &mut text);
        text
    });
}

/// Asserts that each source made by `source` gets errors here exactly if `CPython` rejects
/// it.
fn agree(source: impl Fn(u64) -> Vec<u8>) {
    let scratch = TempDir::new();
    let seeds = seeds(1_000);
    let sources: Vec<Vec<u8>> = seeds.iter().map(|&seed| source(seed)).collect();
    let Some(verdicts) = verdicts_on(&sources, scratch.path()) else {
        println!("skipped: no python3 of version 3.14 or later");
        return;
    };
    let (mut disagreements, mut rejected, mut gaps) = (Vec::new(), 0, 0);
    for ((seed, source), verdict) in seeds.iter().zip(&sources).zip(&verdicts) {
        let tree = support::check(source);
        let text = String::from_utf8_lossy(source);
        match (verdict, tree.errors().first()) {
            (Verdict::Accept, Some(error)) => {
                disagreements.push(format!("TX0_SEED={seed}: CPython accepts, here {error}\n{text}"));
            }
            (Verdict::Reject(message), None) if python::known_gap(message) => gaps += 1,
            (Verdict::Reject(message), None) => {
                disagreements.push(format!("TX0_SEED={seed}: CPython rejects: {message}\n{text}"));
            }
            (Verdict::Reject(_), Some(_)) => rejected += 1,
            _ => {}
        }
    }
    println!(
        "{} programs, {rejected} rejected by both, {gaps} rejected by CPython for a known gap, {} disagreements",
        sources.len(),
        disagreements.len()
    );
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));
}
