use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR, NAME, NAME_REF};

use super::{info, vue};
use crate::scope::{Scopes, Target};
use crate::syntax::{callee, operation, unparen};

/// `ref(0)` returns an object that holds the value in `.value`. Outside templates, where
/// Vue unwraps refs, `count + 1` adds to the object and gives a string, and `count > 0`
/// compares an object. `count.value` is the number.
///
/// Reported are names initialized with `ref`, `shallowRef` or `computed` from Vue that are
/// an operand of an arithmetic or relational operator, or of `++` or `--`.
pub(crate) struct RefUsedWithoutValue(RuleInfo);

impl RefUsedWithoutValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "ref-used-without-value",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue ref is used in arithmetic or a comparison without `.value`, so the ref object is used instead of its value",
        ))
    }
}

impl Default for RefUsedWithoutValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RefUsedWithoutValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !vue::uses_vue(cx) || !cx.text().contains("ref(") && !cx.text().contains("computed(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "+" | "-" | "*" | "/" | "%" | "**" | "<" | ">" | "<=" | ">=") {
                continue;
            }
            for operand in [op.left, op.right].map(unparen) {
                if operand.kind() != NAME_REF {
                    continue;
                }
                let Target::Variable(var) = scopes.resolve(operand) else { continue };
                let is_ref = scopes.bindings(var).any(|b| {
                    b.kind == crate::scope::BindingKind::Const
                        && b.node.first_child().is_some_and(|n| n.kind() == NAME)
                        && b.node.children().last().map(unparen).is_some_and(|v| {
                            v.kind() == CALL_EXPR
                                && callee(v)
                                    .is_some_and(|c| matches!(c.text(), b"ref" | b"shallowRef" | b"computed"))
                        })
                });
                if is_ref {
                    cx.report(
                        operand,
                        format!(
                            "`{}` is a ref; its value is `.value`",
                            String::from_utf8_lossy(operand.text())
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}
