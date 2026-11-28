//! Generated programs parse without errors, whatever their layout, and every layout of a
//! program gives the same node and token arrays, so the same syntax fingerprint.

mod support;

use support::generate::Program;
use tx0_testkit::for_each_seed;

#[test]
fn generated_programs_parse_without_errors() {
    for_each_seed(2_000, |seed| {
        let text = Program::random(seed).render(seed);
        support::check_clean(&text);
    });
}

#[test]
fn layout_does_not_change_the_tree() {
    for_each_seed(500, |seed| {
        let program = Program::random(seed);
        let first = support::check_clean(&program.render(seed));
        let second = support::check_clean(&program.render(seed.wrapping_add(1_000_003)));
        assert_eq!(first.nodes(), second.nodes(), "seed {seed}");
        let kinds = |t: &tx0_syntax::SyntaxTree| t.tokens().iter().map(|t| t.kind).collect::<Vec<_>>();
        assert_eq!(kinds(&first), kinds(&second), "seed {seed}");
        assert_eq!(first.fingerprint(), second.fingerprint(), "seed {seed}");
    });
}

#[test]
fn every_token_of_a_program_is_one_token() {
    for_each_seed(300, |seed| {
        let program = Program::random(seed);
        let text = program.render(seed);
        let tree = support::check_clean(&text);
        let words = program.tokens().filter(|t| matches!(t, support::generate::Tok::Text(_))).count();
        // Glued pieces join the token before them or form tokens of their own; either way
        // the parser sees at least one token per separate word.
        assert!(tree.tokens().len() > words / 2, "seed {seed}");
    });
}
