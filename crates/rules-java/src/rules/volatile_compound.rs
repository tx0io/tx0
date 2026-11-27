use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, VOLATILE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::{holds_monitor, operation};

/// `count++` on a `volatile` field is a read followed by a write, and two threads can both
/// read the old value: one increment is lost. `volatile` makes each read and write visible,
/// not the pair atomic. An `AtomicInteger` or a lock makes the update atomic.
///
/// Reported are `++`, `--` and compound assignments such as `+=` on `volatile` fields of
/// this file, outside `synchronized` code.
pub(crate) struct VolatileCompound(RuleInfo);

impl VolatileCompound {
    pub(crate) fn new() -> Self {
        Self(info(
            "volatile-compound",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a `volatile` field is updated with `++`, `--` or a compound assignment, which is not atomic",
        ))
    }
}

impl Default for VolatileCompound {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VolatileCompound {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut candidates: Vec<_> = cx.nodes_of(PREFIX_EXPR).chain(cx.nodes_of(POSTFIX_EXPR)).collect();
        candidates.extend(cx.nodes_of(ASSIGN_EXPR));
        candidates.sort_by_key(|n| n.text_range().start);
        for expr in candidates {
            let target = if expr.kind() == ASSIGN_EXPR {
                match operation(expr) {
                    Some(op) if op.operator != "=" => op.left,
                    _ => continue,
                }
            } else if expr.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2) {
                let Some(operand) = expr.first_child() else { continue };
                operand
            } else {
                continue;
            };
            let Some(field) = scopes.variable_of(target) else { continue };
            if field.kind != VarKind::Field || !field.has_modifier(VOLATILE_KW) || holds_monitor(expr) {
                continue;
            }
            let name = String::from_utf8_lossy(field.name.text()).into_owned();
            cx.report(expr, format!("this update of the `volatile` field `{name}` is not atomic"))
                .note("two threads can read the same old value; use an atomic class or a lock")
                .emit();
        }
    }
}
