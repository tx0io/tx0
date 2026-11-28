#![allow(dead_code)]

pub(crate) mod corpus;
pub(crate) mod generate;
pub(crate) mod reference;

use tx0_syntax::{SyntaxKind, SyntaxTree};

/// Parses and checks the invariants every tree must satisfy: structural validity and
/// printing back to the input.
pub(crate) fn check(text: &[u8]) -> SyntaxTree {
    let tree = tx0_cpp::parse(text);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    tree
}

pub(crate) fn error_list(tree: &SyntaxTree) -> String {
    tree.errors().iter().map(|error| error.to_string() + "\n").collect()
}

/// Asserts that the text parses without errors and returns the tree.
pub(crate) fn check_clean(text: &str) -> SyntaxTree {
    let tree = check(text.as_bytes());
    assert!(tree.errors().is_empty(), "unexpected errors:\n{}in\n{text}", error_list(&tree));
    tree
}

/// Whether the tree has an ERROR node.
pub(crate) fn has_error_node(tree: &SyntaxTree) -> bool {
    tree.root().descendants().any(|node| node.kind() == SyntaxKind::ERROR)
}

/// The number of ERROR nodes in the tree, and the number of nodes.
pub(crate) fn error_nodes(tree: &SyntaxTree) -> (usize, usize) {
    let mut errors = 0;
    let mut nodes = 0;
    for node in tree.root().descendants() {
        nodes += 1;
        errors += usize::from(node.kind() == SyntaxKind::ERROR);
    }
    (errors, nodes)
}
