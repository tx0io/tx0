use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `if (a) { if (b) { ... } }` with no `else` on either is one condition, `a && b`, spread
/// over two statements and an extra level of nesting.
///
/// Reported when the outer `if` has no `else` and its body holds nothing but the inner `if`,
/// which has no `else` either.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` without `else` holds only another `if` without `else`",
        ))
    }
}

impl Default for CollapsibleIf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CollapsibleIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for outer in cx.nodes_of(IF_STMT) {
            if outer.children().count() != 2 {
                continue;
            }
            let Some(body) = outer.children().nth(1) else { continue };
            let inner = if body.kind() == BLOCK {
                let mut statements = body.children();
                match (statements.next(), statements.next()) {
                    (Some(only), None) => only,
                    _ => continue,
                }
            } else {
                body
            };
            if inner.kind() == IF_STMT && inner.children().count() == 2 && !else_chain(outer) {
                found.push(outer);
            }
        }
        for outer in found {
            let Some(keyword) = outer.first_token() else { continue };
            let range = keyword.text_range();
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            cx.report_span(
                span,
                crate::symbol(outer),
                "this `if` and the one inside it can be one `if` with `&&`",
            )
            .emit();
        }
    }
}

/// Whether an `if` is the `else if` of another, where merging would change the chain.
fn else_chain(stmt: SyntaxNode<'_>) -> bool {
    stmt.parent().is_some_and(|p| p.kind() == IF_STMT && p.children().nth(2) == Some(stmt))
}
