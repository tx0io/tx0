use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, CALL_EXPR, OR_KW};
use tx0_rule::{Context, Rule};

use crate::api::Args;
use crate::syntax::{same_tokens, unparen};

use super::info;

/// `isinstance(x, int) or isinstance(x, float)` repeats the value and the call;
/// `isinstance(x, (int, float))` tests all the types at once.
pub(crate) struct IsinstanceCallsMergeable(RuleInfo);

impl IsinstanceCallsMergeable {
    pub(crate) fn new() -> Self {
        Self(info(
            "isinstance-calls-mergeable",
            Tier::Strict,
            Level::Note,
            &["style"],
            "several `isinstance` calls on the same value are joined with `or`, where one call with a tuple of types says the same",
        ))
    }
}

impl Default for IsinstanceCallsMergeable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IsinstanceCallsMergeable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("isinstance") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !expr.child_tokens().any(|t| t.kind() == OR_KW)
                || expr
                    .parent()
                    .is_some_and(|p| p.kind() == BINARY_EXPR && p.child_tokens().any(|t| t.kind() == OR_KW))
            {
                continue;
            }
            let operands = flatten(expr);
            let subjects: Vec<_> = operands
                .iter()
                .filter_map(|o| {
                    let o = unparen(*o);
                    (o.kind() == CALL_EXPR && crate::api::callee_last(o) == Some(b"isinstance"))
                        .then_some(o)?;
                    let args = Args::of(o)?;
                    (args.positional.len() == 2).then(|| args.positional[0])
                })
                .collect();
            let repeated = subjects
                .iter()
                .enumerate()
                .any(|(i, a)| subjects[i + 1..].iter().any(|b| same_tokens(*a, *b)));
            if repeated {
                cx.report(expr, "one `isinstance` with a tuple of types tests the same").emit();
            }
        }
    }
}

/// The operands of a chain of `or`.
fn flatten(expr: tx0_syntax::SyntaxNode<'_>) -> Vec<tx0_syntax::SyntaxNode<'_>> {
    // A loop with its own stack, as `or` chains can be thousands of operands long.
    let mut out = Vec::new();
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        if node.kind() == BINARY_EXPR && node.child_tokens().any(|t| t.kind() == OR_KW) {
            let children: Vec<_> = node.children().collect();
            stack.extend(children.into_iter().rev());
        } else {
            out.push(node);
        }
    }
    out
}
