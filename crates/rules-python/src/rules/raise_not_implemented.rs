use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{CALL_EXPR, RAISE_STMT};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `raise NotImplemented`: `NotImplemented` is the value binary operators return to let the
/// other operand try, not an exception. Raising it, or calling it, fails with a
/// `TypeError` that hides what was meant: `NotImplementedError`. The name must refer to the
/// builtin.
///
/// The fix writes `NotImplementedError`. It is unsafe only in that the raised exception
/// changes, which is the point.
pub(crate) struct RaiseNotImplemented(RuleInfo);

impl RaiseNotImplemented {
    pub(crate) fn new() -> Self {
        Self(info(
            "raise-not-implemented",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`NotImplemented` is raised instead of `NotImplementedError`",
        ))
    }
}

impl Default for RaiseNotImplemented {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RaiseNotImplemented {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RAISE_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(RAISE_STMT) {
            let Some(raised) = stmt.first_child().map(unparen) else { continue };
            let name =
                if raised.kind() == CALL_EXPR { raised.first_child().map(unparen) } else { Some(raised) };
            let Some(name) = name else { continue };
            // Only a name spelled `NotImplemented` can refer to the builtin.
            if cx.text_of(name) != "NotImplemented" {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(name) != Some("NotImplemented") {
                continue;
            }
            cx.report(name, "`NotImplemented` is not an exception; raise `NotImplementedError`")
                .fix(
                    Applicability::Unsafe,
                    "write `NotImplementedError`",
                    vec![replace(name, "NotImplementedError")],
                )
                .emit();
        }
    }
}
