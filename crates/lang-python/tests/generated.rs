//! Properties of random valid programs: they parse without errors, deterministically,
//! and their layout changes neither the tree nor the fingerprint.

mod support;

use support::generate::Program;
use support::{check_clean, error_list};
use tx0_python::kind::{CLASS_DEF, FUNCTION_DEF};
use tx0_syntax::SyntaxTree;
use tx0_testkit::for_each_seed;

#[test]
fn generated_programs_parse_without_errors() {
    for_each_seed(1_000, |seed| {
        let text = Program::random(seed).render(seed);
        let tree = check_clean(&text);
        assert_eq!(tree, tx0_python::parse(text.as_bytes()), "parsing is deterministic");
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
        let program = Program::random(seed);
        let a = check_clean(&program.render(seed));
        let b = check_clean(&program.render(seed.wrapping_add(1) << 32));
        assert_eq!(a.nodes(), b.nodes());
        assert_eq!(token_kinds(&a), token_kinds(&b));
        assert_eq!(a.fingerprint(), b.fingerprint());
    });
}

/// Every top-level statement is an item with its own fingerprint, and so is every
/// function and class definition, at any depth.
#[test]
fn statements_and_definitions_are_items() {
    for_each_seed(300, |seed| {
        let program = Program::random(seed);
        let tree = check_clean(&program.render(seed));
        let fingerprint = tree.fingerprint();
        let items: Vec<_> = fingerprint.items.iter().map(|&(node, _)| node).collect();
        let expected: Vec<_> = tree
            .root()
            .descendants()
            .filter(|node| {
                node.parent().is_some_and(|parent| parent.id() == tree.root().id())
                    || matches!(node.kind(), FUNCTION_DEF | CLASS_DEF)
            })
            .map(tx0_syntax::SyntaxNode::id)
            .collect();
        assert_eq!(items, expected, "{}", error_list(&tree));
    });
}
