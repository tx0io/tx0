//! Recovery locality: damage inside one declaration leaves the other declarations of the
//! file parsed exactly as before, so their fingerprints and everything cached under them
//! stay valid.

mod support;

use std::collections::BTreeMap;

use support::generate::{Program, Tok};
use tx0_fingerprint::Fingerprint;
use tx0_testkit::Rng;

fn item_fingerprints(text: &str) -> Vec<Fingerprint> {
    support::check(text.as_bytes())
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
        let mut program = Program::random(seed);
        if program.items.len() < 3 {
            return;
        }
        let before = item_fingerprints(&program.render(seed));
        let victim = 1 + rng.index(program.items.len() - 1);
        if !damage(&mut rng, &mut program.items[victim]) {
            return;
        }
        let mut after: BTreeMap<Fingerprint, usize> = BTreeMap::new();
        for fingerprint in item_fingerprints(&program.render(seed)) {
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
    println!("{kept} of {total} undamaged declarations kept");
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

#[test]
fn a_deleted_token_damages_one_declaration() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, |tok| matches!(tok, Tok::Text(_))));
    assert!(share >= 0.99, "{:.1} % of other declarations kept", share * 100.0);
}

#[test]
fn a_deleted_closing_brace_damages_one_declaration() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, |tok| *tok == Tok::Text("}".into())));
    assert!(share >= 0.96, "{:.1} % of other declarations kept", share * 100.0);
}

#[test]
fn a_deleted_closing_paren_damages_one_declaration() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, |tok| *tok == Tok::Text(")".into())));
    assert!(share >= 0.98, "{:.1} % of other declarations kept", share * 100.0);
}
