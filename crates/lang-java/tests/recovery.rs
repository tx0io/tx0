//! Recovery locality: damage inside one top-level declaration leaves the others parsed
//! exactly as before, so their fingerprints and everything cached under them stay valid.

mod support;

use std::collections::BTreeMap;

use support::generate::{Program, Tok};
use tx0_fingerprint::Fingerprint;
use tx0_testkit::Rng;

/// Fingerprints of the top-level items, in order.
fn top_level_fingerprints(text: &str) -> Vec<Fingerprint> {
    let tree = support::check(text.as_bytes());
    let top: Vec<_> = tree.root().children().map(tx0_syntax::SyntaxNode::id).collect();
    tree.fingerprint()
        .items
        .into_iter()
        .filter(|(node, _)| top.contains(node))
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
        let before = top_level_fingerprints(&program.render(seed));
        assert_eq!(before.len(), program.items.len());
        let victim = rng.index(program.items.len());
        if !damage(&mut rng, &mut program.items[victim]) {
            return;
        }
        let mut after: BTreeMap<Fingerprint, usize> = BTreeMap::new();
        for fingerprint in top_level_fingerprints(&program.render(seed)) {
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
    let at = *rng.pick(&candidates);
    tokens.remove(at);
    // A glued token after the deleted one would join the token before it.
    if let Some(Tok::Glued(text)) = tokens.get(at) {
        tokens[at] = Tok::Text(text.clone());
    }
    true
}

fn is(text: &str) -> impl Fn(&Tok) -> bool + '_ {
    move |tok| matches!(tok, Tok::Text(t) if t == text)
}

#[test]
fn a_deleted_token_damages_one_declaration() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, |tok| matches!(tok, Tok::Text(_))));
    assert!(share >= 0.98, "{:.1} % of other declarations kept", share * 100.0);
}

#[test]
fn a_deleted_closing_brace_damages_one_declaration() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, is("}")));
    assert!(share >= 0.95, "{:.1} % of other declarations kept", share * 100.0);
}

#[test]
fn a_deleted_closing_paren_damages_one_declaration() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, is(")")));
    assert!(share >= 0.98, "{:.1} % of other declarations kept", share * 100.0);
}

#[test]
fn a_deleted_opening_brace_damages_one_declaration() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, is("{")));
    assert!(share >= 0.95, "{:.1} % of other declarations kept", share * 100.0);
}
