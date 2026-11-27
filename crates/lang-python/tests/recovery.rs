//! Recovery locality: damage inside one top-level statement leaves the other statements
//! of the file parsed exactly as before, so their fingerprints and everything cached
//! under them stay valid.

mod support;

use std::collections::BTreeMap;

use support::generate::{Program, Tok};
use tx0_fingerprint::Fingerprint;
use tx0_testkit::Rng;

/// Fingerprints of the top-level items. They do not depend on where an item is in the
/// file or how it is laid out.
fn top_level(text: &str) -> Vec<Fingerprint> {
    let tree = support::check(text.as_bytes());
    let root = tree.root().id();
    let fingerprint = tree.fingerprint();
    fingerprint
        .items
        .into_iter()
        .filter(|&(node, _)| tree.node(node).parent().is_some_and(|parent| parent.id() == root))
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
        let victim = rng.index(program.items.len());
        let others: Vec<Fingerprint> = (0..program.items.len())
            .filter(|&index| index != victim)
            .flat_map(|index| top_level(&Program { items: vec![program.items[index].clone()] }.render(seed)))
            .collect();
        if !damage(&mut rng, &mut program.items[victim]) {
            return;
        }
        let mut after: BTreeMap<Fingerprint, usize> = BTreeMap::new();
        for fingerprint in top_level(&program.render(seed)) {
            *after.entry(fingerprint).or_default() += 1;
        }
        for fingerprint in &others {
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

#[test]
fn a_deleted_token_damages_one_statement() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, |tok| matches!(tok, Tok::Text(_))));
    assert!(share >= 0.99, "{:.1} % of other statements kept", share * 100.0);
}

#[test]
fn a_deleted_colon_damages_one_statement() {
    let share = preserved(|rng, tokens| delete_where(rng, tokens, |tok| *tok == Tok::Text(":".into())));
    assert!(share >= 0.99, "{:.1} % of other statements kept", share * 100.0);
}

#[test]
fn a_deleted_closing_bracket_damages_one_statement() {
    let share = preserved(|rng, tokens| {
        delete_where(
            rng,
            tokens,
            |tok| matches!(tok, Tok::Text(text) if matches!(text.as_str(), ")" | "]" | "}")),
        )
    });
    assert!(share >= 0.95, "{:.1} % of other statements kept", share * 100.0);
}

#[test]
fn a_deleted_indent_damages_one_statement() {
    let share = preserved(|rng, tokens| {
        let at = (0..tokens.len()).find(|&i| tokens[i] == Tok::Indent && rng.chance(1, 2));
        let Some(at) = at else { return false };
        tokens.remove(at);
        let close = (at..tokens.len()).find(|&i| tokens[i] == Tok::Dedent).expect("a block is closed");
        tokens.remove(close);
        true
    });
    assert!(share >= 0.99, "{:.1} % of other statements kept", share * 100.0);
}
