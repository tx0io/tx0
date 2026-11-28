use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, IF_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::has_own_line_comment;

/// `if (a) { if (b) { ... } }` with nothing else in the outer `if` and no `else` on either
/// is one condition written as two levels of nesting: `if (a && b) { ... }` says the same
/// with one level less.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` contains only another `if`, and neither has an `else`",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for outer in cx.nodes_of(IF_STMT) {
            if has_else(outer)
                || outer.parent().is_some_and(|p| p.kind() == IF_STMT && p.children().nth(2) == Some(outer))
            {
                continue;
            }
            let Some(then) = outer.children().nth(1) else { continue };
            let inner = if then.kind() == BLOCK {
                let mut statements = then.children();
                match (statements.next(), statements.next()) {
                    (Some(only), None) if !has_own_line_comment(then) => only,
                    _ => continue,
                }
            } else {
                then
            };
            if inner.kind() != IF_STMT || has_else(inner) {
                continue;
            }
            cx.report(inner.first_child().unwrap_or(inner), "this `if` can be merged with the one around it")
                .label(outer.first_child().unwrap_or(outer), "the outer condition")
                .note("join the conditions with `&&`")
                .emit();
        }
    }
}

fn has_else(stmt: SyntaxNode<'_>) -> bool {
    stmt.children().nth(2).is_some()
}
