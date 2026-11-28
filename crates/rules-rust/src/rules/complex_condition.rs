use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_rust::kind::*;

use super::info;
use crate::syntax::item_name;

/// A condition with many `&&` and `||` is hard to read and to get right, especially when
/// both are mixed. Naming parts of it with local variables or small functions says what is
/// being tested. The operators of the largest boolean expression count; one that is part of
/// a larger one is not reported separately. The maximum is the parameter `max_operators`,
/// 4 by default.
pub(crate) struct ComplexCondition(RuleInfo);

impl ComplexCondition {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "complex-condition",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a boolean expression has more `&&` and `||` operators than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_operators".to_owned(),
            default: ParamValue::Integer(4),
            description: "the most `&&` and `||` operators one boolean expression may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for ComplexCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComplexCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_operators")).unwrap_or(usize::MAX);
        for expr in cx.nodes_of(BIN_EXPR) {
            let logical = |n: tx0_syntax::SyntaxNode<'_>| {
                n.kind() == BIN_EXPR && n.child_tokens().any(|t| t.kind() == AMP2 || t.kind() == PIPE2)
            };
            if !logical(expr)
                || expr.parent().is_some_and(|p| {
                    logical(p) || (p.kind() == PAREN_EXPR && p.parent().is_some_and(logical))
                })
            {
                continue;
            }
            let count = std::iter::once(expr)
                .chain(expr.descendants().filter(|d| {
                    !d.ancestors()
                        .take_while(|a| *a != expr)
                        .any(|a| matches!(a.kind(), CLOSURE_EXPR | BLOCK | ARG_LIST | MACRO_ARGS))
                }))
                .filter(|d| logical(*d))
                .count();
            if count > max {
                cx.report(
                    expr,
                    format!("this condition has {count} `&&` and `||` operators, more than {max}"),
                )
                .note("name parts of it with variables or functions")
                .emit();
            }
        }
        let _ = item_name;
    }
}
