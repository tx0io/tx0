use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, ELSE_KW, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::TriviaClass;

use super::info;

/// `if (a) { if (b) { ... } }` without an `else` on either is `if (a && b) { ... }`, which
/// says the same with one level of nesting less.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` is the only statement in another `if` without `else`, and both can be merged",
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
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.child_tokens().any(|t| t.kind() == ELSE_KW) {
                continue;
            }
            let Some(body) = stmt.children().nth(1) else { continue };
            let inner = if body.kind() == BLOCK {
                let statements: Vec<_> = body.children().collect();
                match statements.as_slice() {
                    [one] => *one,
                    _ => continue,
                }
            } else {
                body
            };
            if inner.kind() != IF_STMT
                || inner.child_tokens().any(|t| t.kind() == ELSE_KW)
                || stmt.parent().is_some_and(|p| p.kind() == IF_STMT)
            {
                continue;
            }
            if inner
                .first_token()
                .is_some_and(|t| t.leading_trivia().any(|p| p.class() == TriviaClass::Comment))
            {
                continue;
            }
            cx.report(inner, "this `if` can be merged with the one around it").emit();
        }
    }
}
