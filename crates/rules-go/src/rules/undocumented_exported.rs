use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PACKAGE_CLAUSE, RECEIVER, TYPE_DECL, TYPE_SPEC};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// An exported function, method or type is part of the package's API, and `go doc` shows
/// its comment as its documentation. Without one, users read the source to learn what it
/// does and what it expects.
///
/// Reported are exported functions, methods of exported types and exported types declared
/// at the top level without a comment right before them, in files other than tests and
/// outside `package main`. A type in a parenthesized group may have its comment before the
/// group.
pub(crate) struct UndocumentedExported(RuleInfo);

impl UndocumentedExported {
    pub(crate) fn new() -> Self {
        Self(info(
            "undocumented-exported",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an exported function, method or type has no doc comment",
        ))
    }
}

impl Default for UndocumentedExported {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a comment on lines of its own comes before a node. A comment at the end of the
/// line before belongs to that line.
fn documented(node: SyntaxNode<'_>) -> bool {
    let Some(token) = node.first_token() else { return false };
    let mut line_start = token.text_range().start == 0;
    for piece in token.leading_trivia() {
        match piece.class() {
            tx0_syntax::TriviaClass::Comment if line_start => return true,
            tx0_syntax::TriviaClass::Whitespace if piece.text().contains(&b'\n') => line_start = true,
            _ => {}
        }
    }
    false
}

fn exported(name: &[u8]) -> bool {
    name.first().is_some_and(u8::is_ascii_uppercase)
}

impl Rule for UndocumentedExported {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") {
            return;
        }
        let root = cx.tree().root();
        let main = root
            .child(PACKAGE_CLAUSE)
            .and_then(|p| p.child_token(IDENT))
            .is_some_and(|n| n.text() == b"main");
        if main {
            return;
        }
        let mut found = Vec::new();
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(name) = function.child_token(IDENT) else { continue };
            let receiver_exported = function.child(RECEIVER).is_none_or(|r| {
                r.descendants()
                    .find(|n| n.kind() == tx0_go::kind::TYPE_NAME)
                    .and_then(|t| t.child_token(IDENT))
                    .is_some_and(|t| exported(t.text()))
            });
            if exported(name.text()) && receiver_exported && !documented(function) {
                found.push((function, name));
            }
        }
        for spec in cx.nodes_of(TYPE_SPEC) {
            let Some(name) = spec.child_token(IDENT) else { continue };
            let decl = spec.parent().filter(|d| d.kind() == TYPE_DECL);
            if exported(name.text()) && !documented(spec) && !decl.is_some_and(documented) {
                found.push((spec, name));
            }
        }
        found.sort_by_key(|(_, name)| name.text_range().start);
        for (node, name) in found {
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(node),
                format!("`{}` is exported without a doc comment", String::from_utf8_lossy(name.text())),
            )
            .emit();
        }
    }
}
