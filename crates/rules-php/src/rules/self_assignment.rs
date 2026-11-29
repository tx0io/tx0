use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ASSIGN_EXPR, EQ, PROPERTY_FETCH, STATIC_PROPERTY, VARIABLE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{may_vary, operation, recovered, same_tokens_any_case, snippet, unparen};

/// `$x = $x`, `$this->name = $this->name`: assigning something to itself does nothing, and
/// usually stands for an assignment to something else, as in a constructor that meant
/// `$this->name = $name`. Targets that call something on the way may name different
/// places on each side and are left alone, and so are elements, as `$s[0] = $s[0]`, which
/// is written on purpose to make PHP copy a shared string or array.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable is assigned to itself",
        ))
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.op.kind() != EQ || expr.child_tokens().count() > 1 {
                continue;
            }
            let (target, value) = (unparen(op.left), unparen(op.right));
            if !matches!(target.kind(), VARIABLE | PROPERTY_FETCH | STATIC_PROPERTY)
                || !same_tokens_any_case(target, value)
                || may_vary(target)
                || recovered(expr)
            {
                continue;
            }
            let text = snippet(target);
            cx.report(expr, format!("`{text}` is assigned to itself"))
                .note("an assignment of a variable to itself has no effect")
                .emit();
        }
    }
}
