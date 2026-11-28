use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{CONDITIONAL_EXPR, NAME_REF};
use tx0_rule::replace;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, operation, unparen};

/// `a == null ? b == null : a.equals(b)` is the body of `Objects.equals(a, b)`, written out
/// with a chance to get a branch wrong.
///
/// Reported is that conditional expression with simple names. The fix writes
/// `java.util.Objects.equals(a, b)`.
pub(crate) struct NullSafeEqualsByHand(RuleInfo);

impl NullSafeEqualsByHand {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-safe-equals-by-hand",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "two values are compared with a null check written out, where `Objects.equals` does the same",
        ))
    }
}

impl Default for NullSafeEqualsByHand {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullSafeEqualsByHand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<_> = expr.children().map(unparen).collect();
            let [cond, yes, no] = parts.as_slice() else { continue };
            let Some(a) = null_test(*cond) else { continue };
            let Some(b) = null_test(*yes) else { continue };
            let equals = Call::of(*no).is_some_and(|c| {
                c.named("equals")
                    && c.receiver.is_some_and(|r| unparen(r).text() == a.text())
                    && c.arguments().next().is_some_and(|x| unparen(x).text() == b.text())
            });
            if equals && a.text() != b.text() {
                found.push((expr, a, b));
            }
        }
        for (expr, a, b) in found {
            let text = format!("java.util.Objects.equals({}, {})", cx.text_of(a), cx.text_of(b));
            cx.report(expr, "`Objects.equals` compares these with the null check included")
                .fix(Applicability::Safe, "call Objects.equals", vec![replace(expr, text)])
                .emit();
        }
    }
}

/// The name tested in `name == null`.
fn null_test(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let op = operation(unparen(expr)).filter(|o| o.operator == "==")?;
    let (left, right) = (unparen(op.left), unparen(op.right));
    if right.text() == b"null" && left.kind() == NAME_REF {
        return Some(left);
    }
    (left.text() == b"null" && right.kind() == NAME_REF).then_some(right)
}
