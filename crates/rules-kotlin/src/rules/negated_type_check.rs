use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `x !is T` and `x !in c` say the same as `!(x is T)` and `!(x in c)` with fewer
/// parentheses.
pub(crate) struct NegatedTypeCheck(RuleInfo);

impl NegatedTypeCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-is-or-in",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`!(x is T)` or `!(x in c)` negates a check that has a negated form of its own",
        ))
    }
}

impl Default for NegatedTypeCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedTypeCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(PREFIX_EXPR) {
            if node.first_token().is_none_or(|t| t.kind() != BANG) {
                continue;
            }
            let Some(paren) = node.first_child() else { continue };
            if paren.kind() != PAREN_EXPR {
                continue;
            }
            let Some(inner) = paren.first_child() else { continue };
            let Some(op) = operator(inner) else { continue };
            let negated = match (inner.kind(), op.kind()) {
                (IS_EXPR, IS_KW) => "!is",
                (BINARY_EXPR, IN_KW) => "!in",
                _ => continue,
            };
            let Some((left, right)) = operands(inner) else { continue };
            let replacement = format!("{} {negated} {}", text(left), text(right));
            cx.report(node, format!("`{negated}` says this without the negation"))
                .fix(
                    Applicability::Safe,
                    format!("use `{negated}`"),
                    vec![tx0_rule::replace(node, replacement)],
                )
                .emit();
        }
    }
}
