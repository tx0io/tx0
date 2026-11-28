#![allow(dead_code)]

use tx0_sql::Dialect;
use tx0_syntax::SyntaxTree;

/// Parses and checks the invariants every tree must satisfy: structural validity and
/// printing back to the input.
pub(crate) fn check(text: &[u8], dialect: Dialect) -> SyntaxTree {
    let tree = tx0_sql::parse(text, dialect);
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
pub(crate) fn check_clean(text: &str, dialect: Dialect) -> SyntaxTree {
    let tree = check(text.as_bytes(), dialect);
    assert!(tree.errors().is_empty(), "unexpected errors in {dialect:?}:\n{}in\n{text}", error_list(&tree));
    tree
}
