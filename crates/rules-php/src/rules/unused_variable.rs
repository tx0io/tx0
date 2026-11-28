use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, scopes};
use crate::scope::Access;
use crate::syntax::is_superglobal;

/// A local variable that a function assigns but never reads: the assignment does nothing,
/// and often a later line meant to use the variable reads another one. Parameters,
/// variables bound by `foreach`, `list`, `catch`, `global` or `static`, variables bound by
/// reference, and names that start with `$_` or say they are unused are left alone, and
/// so are functions whose variables cannot be known from their text.
pub(crate) struct UnusedVariable(RuleInfo);

impl UnusedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-variable",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local variable is assigned but never read",
        ))
    }
}

impl Rule for UnusedVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = scopes(cx);
        for function in &scopes.functions {
            if function.dynamic {
                continue;
            }
            for (name, uses) in &function.variables {
                let lower = name.to_ascii_lowercase();
                if is_superglobal(name)
                    || name.starts_with('_')
                    || ["unused", "dummy", "ignore", "ignored"].iter().any(|w| lower.starts_with(w))
                    || function.references.contains(name)
                {
                    continue;
                }
                let read = uses.iter().any(|u| {
                    matches!(
                        u.access,
                        Access::Read | Access::GuardedRead | Access::ReadWrite | Access::Binding
                    )
                });
                if read {
                    continue;
                }
                // Writes by `foreach` and destructuring name values that must be bound to
                // reach others; a variable written that way anywhere is left alone.
                let plain =
                    |id| cx.tree().node(id).parent().is_some_and(|p| p.kind() == tx0_php::kind::ASSIGN_EXPR);
                let writes: Vec<_> = uses.iter().filter(|u| u.access == Access::Write).collect();
                if writes.is_empty() || !writes.iter().all(|w| plain(w.node)) {
                    continue;
                }
                let node = cx.tree().node(writes[0].node);
                cx.report(node, format!("`${name}` is assigned but never read"))
                    .note("the assignment has no effect; remove it or use the variable")
                    .emit();
            }
        }
    }
}
