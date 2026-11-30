//! The Go language pack: parsing, symbols and rules for Go.
//!
//! The rules here look at the syntax of one file and at what its names refer to, as
//! [`scope`] resolves them. Each one is precise enough to be right without knowing types:
//! when a case can only be decided with types, or with other files, the rule stays silent.
//! Rules that need to follow values along paths use the bodies that [`lower`] builds
//! in the shared IR, and the analyses of `tx0-dataflow` over them.

use tx0_go::kind::{FUNC_DECL, IDENT, RECEIVER, TYPE_NAME, TYPE_SPEC};
use tx0_rule::LanguagePack;
use tx0_syntax::SyntaxNode;

pub mod calls;
mod comparison;
mod deep;
mod http;
pub mod lower;
mod paths;
mod request;
mod resource;
mod rules;
pub mod scope;
mod sql;
mod syntax;
mod taint;
mod version;

pub use rules::all as rules;

/// Whether a path holds tests: Go's tools build files ending in `_test.go` only for tests.
fn tests(path: &str) -> bool {
    path.ends_with("_test.go")
}

/// The Go pack with all its rules.
#[must_use]
pub fn pack() -> LanguagePack {
    LanguagePack {
        language: &tx0_go::GO,
        extensions: &["go"],
        parse: tx0_go::parse,
        symbol,
        symbol_path: None,
        comment_body,
        skips,
        tests,
        generated,
        imports: Some(scope::import_paths),
        rules: tx0_rule::Rules::lazy(rules::all),
        summarize: Some(taint::summarize),
        recognizes: None,
    }
}

/// The pack with only the given rules, for tests.
#[must_use]
pub fn pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack { rules: rules.into(), ..pack() }
}

/// `Type.Method` for methods, `Function` for functions, the type name inside type
/// declarations, and an empty path at the top level.
fn symbol(node: SyntaxNode<'_>) -> String {
    for ancestor in std::iter::once(node).chain(node.ancestors()) {
        match ancestor.kind() {
            k if k == FUNC_DECL => {
                let name = ident(ancestor).unwrap_or_default();
                return match ancestor.child(RECEIVER).and_then(receiver_type) {
                    Some(receiver) => format!("{receiver}.{name}"),
                    None => name,
                };
            }
            k if k == TYPE_SPEC => return ident(ancestor).unwrap_or_default(),
            _ => {}
        }
    }
    String::new()
}

fn ident(node: SyntaxNode<'_>) -> Option<String> {
    node.child_token(IDENT).map(|t| String::from_utf8_lossy(t.text()).into_owned())
}

/// The type name of a receiver such as `(s *Server)` or `(Server)`.
fn receiver_type(receiver: SyntaxNode<'_>) -> Option<String> {
    ident(receiver.descendants().find(|n| n.kind() == TYPE_NAME)?)
}

fn comment_body(comment: &str) -> &str {
    comment
        .strip_prefix("//")
        .or_else(|| comment.strip_prefix("/*").map(|c| c.strip_suffix("*/").unwrap_or(c)))
        .unwrap_or(comment)
}

/// The go tool ignores directories named `testdata` and files and directories whose names
/// start with `_` or `.`; so do we.
fn skips(path: &str) -> bool {
    if tx0_rule::vendored::path(path) {
        return true;
    }
    path.split('/').any(|part| part == "testdata" || part.starts_with('_') || part.starts_with('.'))
}

/// The marker Go's tools look for: a line `// Code generated ... DO NOT EDIT.` before the
/// package clause.
fn generated(text: &str) -> bool {
    if tx0_rule::vendored::text(text) {
        return true;
    }
    text.lines()
        .take_while(|line| !line.starts_with("package "))
        .any(|line| line.starts_with("// Code generated ") && line.trim_end().ends_with(" DO NOT EDIT."))
}
