//! Recovery locality: damage inside one top-level statement leaves the others parsed
//! exactly as before, so their fingerprints and everything cached under them stay valid.

mod support;

use std::collections::BTreeMap;

use support::generate::{Program, Tok};
use tx0_fingerprint::Fingerprint;
use tx0_testkit::Rng;
use tx0_ts::Dialect;

fn item_fingerprints(text: &str, dialect: Dialect) -> Vec<Fingerprint> {
    support::check(text.as_bytes(), dialect)
        .fingerprint()
        .items
        .into_iter()
        .map(|(_, fingerprint)| fingerprint)
        .collect()
}

/// Share of the undamaged items whose fingerprint is still found after damaging one item
/// with `damage`, over many programs.
fn preserved(damage: fn(&mut Rng, &mut Vec<Tok>) -> bool) -> f64 {
    let (mut kept, mut total) = (0usize, 0usize);
    // A share is measured on a fixed sample, whatever `TX0_CASES` asks of the other tests.
    (0..2_000u64).for_each(|seed| {
        let mut rng = Rng::new(seed);
        let dialect = *rng.pick(&[Dialect::TYPESCRIPT, Dialect::TSX, Dialect::JAVASCRIPT]);
        let mut program = Program::random(seed, dialect);
        if program.items.len() < 3 {
            return;
        }
        let before = item_fingerprints(&program.render(seed), dialect);
        let victim = rng.index(program.items.len());
        if !damage(&mut rng, &mut program.items[victim]) {
            return;
        }
        let mut after: BTreeMap<Fingerprint, usize> = BTreeMap::new();
        for fingerprint in item_fingerprints(&program.render(seed), dialect) {
            *after.entry(fingerprint).or_default() += 1;
        }
        for (_, fingerprint) in before.iter().enumerate().filter(|&(index, _)| index != victim) {
            total += 1;
            if let Some(count) = after.get_mut(fingerprint).filter(|count| **count > 0) {
                *count -= 1;
                kept += 1;
            }
        }
    });
    println!("{kept} of {total} undamaged statements kept");
    #[allow(clippy::cast_precision_loss)]
    let share = kept as f64 / total.max(1) as f64;
    share
}

fn delete_where(rng: &mut Rng, tokens: &mut Vec<Tok>, pick: impl Fn(&Tok) -> bool) -> bool {
    let candidates: Vec<usize> = (0..tokens.len()).filter(|&i| pick(&tokens[i])).collect();
    if candidates.is_empty() {
        return false;
    }
    tokens.remove(*rng.pick(&candidates));
    true
}

fn is(text: &str) -> impl Fn(&Tok) -> bool + '_ {
    move |tok| matches!(tok, Tok::Text(t) if t == text)
}

#[test]
fn a_deleted_token_damages_one_statement() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, |tok| matches!(tok, Tok::Text(_))));
    assert!(share >= 0.98, "{:.1} % of other statements kept", share * 100.0);
}

#[test]
fn a_deleted_closing_brace_damages_one_statement() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, is("}")));
    assert!(share >= 0.95, "{:.1} % of other statements kept", share * 100.0);
}

#[test]
fn a_deleted_closing_paren_damages_one_statement() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, is(")")));
    assert!(share >= 0.98, "{:.1} % of other statements kept", share * 100.0);
}
