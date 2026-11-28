use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BINARY_EXPR, JSX_EXPRESSION};

use super::info;
use crate::syntax::{member, operation, unparen};

/// `a && b` gives `a` when it is falsy. React renders `false`, `null` and `undefined` as
/// nothing, but renders the number `0` as text, so a length or count of zero appears on
/// the page. `items.length > 0 && ...` or a conditional expression avoids that.
///
/// Reported are `&&` expressions inside JSX whose left side is a `.length` or `.size`
/// property and whose right side is JSX.
pub(crate) struct NumberBeforeJsxAnd(RuleInfo);

impl NumberBeforeJsxAnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "number-before-jsx-and",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "JSX renders `{items.length && <List />}`, which shows `0` when the list is empty",
        ))
    }
}

impl Default for NumberBeforeJsxAnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NumberBeforeJsxAnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("&&") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "&&") else { continue };
            let in_jsx = expr.parent().is_some_and(|p| {
                p.kind() == JSX_EXPRESSION && p.parent().is_some_and(crate::jsx::is_element)
            });
            if !in_jsx || !crate::jsx::is_element(unparen(op.right)) {
                continue;
            }
            let Some((_, name)) = member(op.left) else { continue };
            if name == "length" || name == "size" {
                cx.report(op.left, format!("when `{name}` is 0, this renders `0` instead of nothing")).emit();
            }
        }
    }
}
