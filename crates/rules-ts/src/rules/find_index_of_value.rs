use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, NAME, NAME_REF, PARAM, PARAM_LIST};

use super::info;
use crate::syntax::{arguments, callee_name, operation, unparen};

/// `list.findIndex((x) => x === value)` searches for one value with a function call per
/// element; `list.indexOf(value)` does the same directly.
///
/// Reported are `findIndex` and `findLastIndex` calls whose callback has one parameter and
/// only compares it with `===` to an expression that does not use it.
pub(crate) struct FindIndexOfValue(RuleInfo);

impl FindIndexOfValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "find-index-of-value",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`findIndex` is given a callback that only compares with a value, which `indexOf` does",
        ))
    }
}

impl Default for FindIndexOfValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FindIndexOfValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("ndIndex(") {
            return;
        }
        for call in cx.nodes_of(tx0_ts::kind::CALL_EXPR) {
            let Some(name) = callee_name(call).filter(|n| *n == "findIndex" || *n == "findLastIndex") else {
                continue;
            };
            let Some(callback) =
                arguments(call).first().map(|a| unparen(*a)).filter(|f| f.kind() == ARROW_FUNCTION)
            else {
                continue;
            };
            let params: Vec<_> = callback.child(PARAM_LIST).map_or_else(
                || callback.children().filter(|c| c.kind() == NAME).collect(),
                |l| l.children().filter(|p| p.kind() == PARAM).collect(),
            );
            let [param] = params.as_slice() else { continue };
            let Some(param_name) = (if param.kind() == NAME { Some(*param) } else { param.child(NAME) })
                .map(tx0_syntax::SyntaxNode::text)
            else {
                continue;
            };
            let Some(body) = callback.children().last().map(unparen) else { continue };
            let Some(op) = operation(body).filter(|o| o.operator == "===") else { continue };
            let is_param =
                |n: tx0_syntax::SyntaxNode<'_>| unparen(n).kind() == NAME_REF && n.text() == param_name;
            let uses_param = |n: tx0_syntax::SyntaxNode<'_>| {
                std::iter::once(n)
                    .chain(n.descendants())
                    .any(|d| d.kind() == NAME_REF && d.text() == param_name)
            };
            if (is_param(op.left) && !uses_param(op.right)) || (is_param(op.right) && !uses_param(op.left)) {
                let replacement = if name == "findIndex" { "indexOf" } else { "lastIndexOf" };
                cx.report(call, format!("this searches for one value, which `{replacement}` does")).emit();
            }
        }
    }
}
