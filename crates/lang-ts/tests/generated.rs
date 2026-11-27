//! Properties of random valid programs in every dialect: they parse without errors,
//! deterministically, and their layout changes neither the tree nor the fingerprint.

mod support;

use support::generate::Program;
use support::{check_clean, error_list};
use tx0_syntax::SyntaxTree;
use tx0_testkit::for_each_seed;
use tx0_ts::Dialect;

const DIALECTS: [Dialect; 3] = [Dialect::TYPESCRIPT, Dialect::TSX, Dialect::JAVASCRIPT];

fn dialect(seed: u64) -> Dialect {
    DIALECTS[usize::try_from(seed % 3).unwrap()]
}

#[test]
fn generated_programs_parse_without_errors() {
    for_each_seed(1_000, |seed| {
        let dialect = dialect(seed);
        let text = Program::random(seed, dialect).render(seed);
        let tree = check_clean(&text, dialect);
        assert_eq!(tree, tx0_ts::parse(text.as_bytes(), dialect), "parsing is deterministic");
    });
}

fn token_kinds(tree: &SyntaxTree) -> Vec<u16> {
    tree.tokens().iter().map(|token| token.kind.raw()).collect()
}

/// Layout only moves byte offsets and trivia; the node array and the token kinds stay the
/// same, and so do the fingerprints of the file and of every item.
#[test]
fn layout_changes_nothing_but_offsets() {
    for_each_seed(1_000, |seed| {
        let dialect = dialect(seed);
        let program = Program::random(seed, dialect);
        let a = check_clean(&program.render(seed), dialect);
        let b = check_clean(&program.render(seed.wrapping_add(1) << 32), dialect);
        assert_eq!(a.nodes(), b.nodes());
        assert_eq!(token_kinds(&a), token_kinds(&b));
        assert_eq!(a.fingerprint(), b.fingerprint());
    });
}

/// Every top-level statement and declaration is an item with its own fingerprint.
#[test]
fn every_top_level_statement_is_an_item() {
    for_each_seed(300, |seed| {
        let dialect = dialect(seed);
        let program = Program::random(seed, dialect);
        let tree = check_clean(&program.render(seed), dialect);
        let fingerprint = tree.fingerprint();
        assert_eq!(fingerprint.items.len(), program.items.len(), "{}", error_list(&tree));
        let children: Vec<_> = tree.root().children().map(tx0_syntax::SyntaxNode::id).collect();
        let items: Vec<_> = fingerprint.items.iter().map(|&(node, _)| node).collect();
        assert_eq!(items, children);
    });
}
