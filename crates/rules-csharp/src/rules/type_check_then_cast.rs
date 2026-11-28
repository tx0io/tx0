use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CAST_EXPR, CONSTANT_PATTERN, IF_STMT, IS_EXPR, TYPE_PATTERN};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{plain_path, same_tokens, unparen};
use crate::types::type_child;

/// `if (shape is Circle) { var c = (Circle)shape; ... }` checks the type twice. A pattern,
/// `if (shape is Circle c)`, tests and converts at once.
pub(crate) struct TypeCheckThenCast(RuleInfo);

impl TypeCheckThenCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-check-then-cast",
            Tier::Strict,
            Level::Warning,
            &["performance", "style"],
            "a value is tested with `is` and then cast to the same type",
        ))
    }
}

impl Default for TypeCheckThenCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeCheckThenCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(cond) = stmt.first_child().map(unparen) else { continue };
            if cond.kind() != IS_EXPR {
                continue;
            }
            let Some(value) = cond.first_child() else { continue };
            let Some(pattern) = cond.children().nth(1) else { continue };
            if !plain_path(value) || !(pattern.kind() == TYPE_PATTERN || pattern.kind() == CONSTANT_PATTERN) {
                continue;
            }
            let Some(then) = stmt.children().nth(1) else { continue };
            let cast = then.descendants().find(|n| {
                n.kind() == CAST_EXPR
                    && type_child(*n)
                        .is_some_and(|t| same_tokens(t, pattern.first_child().unwrap_or(pattern)))
                    && n.children().last().is_some_and(|v| same_tokens(unparen(v), value))
            });
            if let Some(cast) = cast {
                cx.report(cast, "the value was already tested for this type")
                    .note("use a declaration pattern such as `is T name`")
                    .emit();
            }
        }
    }
}
