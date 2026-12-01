use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{COMPOUND_STMT, ELSE_KW, IF_STMT};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;

/// `if (a) { if (b) { ... } }`: the two conditions can be joined with `&&`, which saves a
/// level of nesting.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::All,
            Level::Warning,
            &["style"],
            "an `if` without `else` holds only another `if` without `else`, which could be one condition",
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
        let scopes = Scopes::of(cx);
        for outer in cx.nodes_of(IF_STMT) {
            if outer.child_token(ELSE_KW).is_some() {
                continue;
            }
            let Some(body) = outer.children().nth(1) else { continue };
            let inner = if body.kind() == COMPOUND_STMT {
                let children: Vec<_> = body.children().collect();
                match children.as_slice() {
                    [only] => Some(*only),
                    _ => None,
                }
            } else {
                Some(body)
            };
            let Some(inner) = inner.filter(|i| i.kind() == IF_STMT && i.child_token(ELSE_KW).is_none())
            else {
                continue;
            };
            if !as_written(&scopes, outer) {
                continue;
            }
            // An `if constexpr` cannot be joined with a runtime `if`: the inner condition
            // may only compile in the branch the outer one keeps.
            let constexpr =
                |s: tx0_syntax::SyntaxNode<'_>| s.child_token(tx0_cpp::kind::CONSTEXPR_KW).is_some();
            if constexpr(outer) || constexpr(inner) {
                continue;
            }
            let Some(keyword) = inner.first_token() else { continue };
            let range = keyword.text_range();
            let symbol = crate::symbol(inner);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                "this `if` can be joined with the one around it",
            )
            .emit();
        }
    }
}
