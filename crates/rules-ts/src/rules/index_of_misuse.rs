use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{
    Constant, arguments, callee_name, constant, member, one_line, operation, recovered, unparen,
};

/// Two ways to get `indexOf` wrong:
///
/// - `name.indexOf(" ") > 0` misses a match at the start, at index 0. `>= 0` or
///   `includes` tests whether there is a match at all.
/// - `values.indexOf(NaN)` is always `-1`, since `indexOf` compares with `===` and NaN
///   equals nothing; `includes` and `findIndex(Number.isNaN)` find it.
///
/// `lastIndexOf` counts too. NaN must be the global one.
pub(crate) struct IndexOfMisuse(RuleInfo);

impl IndexOfMisuse {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-of-misuse",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`indexOf` is tested with `> 0`, which misses index 0, or searches for NaN, which it never finds",
        ))
    }
}

impl Default for IndexOfMisuse {
    fn default() -> Self {
        Self::new()
    }
}

fn is_index_of(call: SyntaxNode<'_>) -> bool {
    call.kind() == CALL_EXPR
        && matches!(callee_name(call), Some("indexOf" | "lastIndexOf"))
        && call.first_child().and_then(member).is_some()
}

impl Rule for IndexOfMisuse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR, CALL_EXPR]).text(&["ndexOf"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Both findings are about calls of `indexOf` or `lastIndexOf`.
        if !cx.text().contains("ndexOf") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let zero = |e| constant(e) == Some(Constant::Number(0.0));
            let positive = (op.operator == ">" && is_index_of(unparen(op.left)) && zero(op.right))
                || (op.operator == "<" && zero(op.left) && is_index_of(unparen(op.right)));
            if positive && !recovered(expr) {
                cx.report(expr, format!("`{}` misses a match at index 0", one_line(cx, expr)))
                    .note("use `>= 0` or `includes` to test for any match")
                    .emit();
            }
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !is_index_of(call) {
                continue;
            }
            let Some(first) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let nan = scopes.global(first) == Some("NaN")
                || member(first).is_some_and(|(o, n)| n == "NaN" && scopes.global(o) == Some("Number"));
            if nan && !recovered(call) {
                cx.report(call, "`indexOf` never finds NaN, since NaN equals nothing")
                    .note("use `includes(NaN)` or `findIndex(Number.isNaN)`")
                    .emit();
            }
        }
    }
}
