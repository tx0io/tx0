#![allow(dead_code)]

use tx0_css::Dialect;
use tx0_syntax::SyntaxTree;

/// Parses and checks the invariants every tree must satisfy: structural validity and
/// printing back to the input.
pub(crate) fn check_in(text: &[u8], dialect: Dialect) -> SyntaxTree {
    let tree = tx0_css::parse(text, dialect);
    if let Err(error) = tree.validate() {
        panic!("invalid tree: {error}\n{}", String::from_utf8_lossy(text));
    }
    assert!(tree.print() == text, "the tree does not print back to the input");
    tree
}

pub(crate) fn check(text: &[u8]) -> SyntaxTree {
    check_in(text, Dialect::CSS)
}

pub(crate) fn error_list(tree: &SyntaxTree) -> String {
    tree.errors().iter().map(|error| error.to_string() + "\n").collect()
}

/// Asserts that the text parses without errors and returns the tree.
pub(crate) fn check_clean_in(text: &str, dialect: Dialect) -> SyntaxTree {
    let tree = check_in(text.as_bytes(), dialect);
    assert!(tree.errors().is_empty(), "unexpected errors:\n{}in\n{text}", error_list(&tree));
    tree
}

pub(crate) fn check_clean(text: &str) -> SyntaxTree {
    check_clean_in(text, Dialect::CSS)
}

/// The dialect of a file by its extension.
pub(crate) fn dialect_of(path: &std::path::Path) -> Option<Dialect> {
    match path.extension()?.to_str()? {
        "css" => Some(Dialect::CSS),
        "scss" => Some(Dialect::SCSS),
        "less" => Some(Dialect::LESS),
        _ => None,
    }
}
