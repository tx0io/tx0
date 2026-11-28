use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BLOCK, ELSE_KW, IF_STMT};

use super::{info, shape};

/// `if (a) { if (b) { ... } }`, where neither statement has an `else`, runs its body only
/// when both conditions hold, which `if (a && b)` says in one place with one level of
/// nesting less.
///
/// The inner `if` must be the only statement of the outer one, directly or as the only
/// statement of its block.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an if statement without else is the only statement of another",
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
            if outer.child_token(ELSE_KW).is_some() {
                continue;
            }
            let Some(then) = outer.children().nth(1) else { continue };
            let inner = if then.kind() == BLOCK {
                let mut statements = then.children();
                match (statements.next(), statements.next()) {
                    (Some(only), None) => only,
                    _ => continue,
                }
            } else {
                then
            };
            if inner.kind() != IF_STMT || inner.child_token(ELSE_KW).is_some() {
                continue;
            }
            let Some(keyword) = inner.first_token() else { continue };
            cx.report_span(
                shape::span_of(keyword),
                crate::symbol(inner),
                "this `if` can be merged with the enclosing one using `&&`",
            )
            .emit();
        }
    }
}
