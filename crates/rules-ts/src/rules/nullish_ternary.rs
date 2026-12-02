use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};
use tx0_ts::kind::{CONDITIONAL_EXPR, NAME_REF};

use super::info;
use crate::syntax::{Constant, constant, operation, same_tokens, unparen};

/// `x != null ? x : fallback` and `x !== undefined ? x : fallback` choose a fallback for a
/// missing value, which `x ?? fallback` writes without repeating `x`.
///
/// Reported are conditional expressions whose condition compares a value with `!= null`,
/// `!== null`, `!== undefined` or `!= undefined`, whose first branch is that value, or the
/// same comparisons with `==` and the branches swapped.
///
/// Not reported in a JavaScript file whose `package.json` names an older Node in
/// `engines.node`: `??` came with Node 14.
pub(crate) struct NullishTernary(RuleInfo);

impl NullishTernary {
    pub(crate) fn new() -> Self {
        Self(info(
            "nullish-ternary",
            Tier::All,
            Level::Warning,
            &["style"],
            "a conditional expression checks for `null` or `undefined` to pick a fallback, which `??` does directly",
        ))
    }
}

impl Default for NullishTernary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullishTernary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::syntax_before(cx, (14, 0)) {
            return;
        }
        if !cx.text_has("null ?") && !cx.text_has("undefined ?") {
            return;
        }
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<_> = expr.children().collect();
            let [condition, yes, no] = parts.as_slice() else { continue };
            let Some(op) = operation(unparen(*condition)) else { continue };
            let empty = |n: tx0_syntax::SyntaxNode<'_>| {
                constant(n) == Some(Constant::Null) || (n.kind() == NAME_REF && n.text() == b"undefined")
            };
            let (value, other) = if empty(op.right) {
                (op.left, op.right)
            } else if empty(op.left) {
                (op.right, op.left)
            } else {
                continue;
            };
            let _ = other;
            let kept = match op.operator {
                "!=" | "!==" => *yes,
                "==" | "===" => *no,
                _ => continue,
            };
            if same_tokens(unparen(value), unparen(kept)) && !crate::syntax::may_vary(value) {
                cx.report(expr, "this picks a fallback for `null` or `undefined`, which `??` does").emit();
            }
        }
    }
}
