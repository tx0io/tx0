use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::VARIABLE_REF;

use super::info;
use crate::syntax::dialect;

/// `@@IDENTITY` returns the last identity value made in the session, in any scope: if an
/// insert fires a trigger that inserts into another table, it returns that table's value.
/// `SCOPE_IDENTITY()` returns the value of the insert in the current scope.
///
/// The fix writes `SCOPE_IDENTITY()`; it is unsafe, since code may rely on the trigger's
/// value on purpose.
pub(crate) struct IdentityGlobal(RuleInfo);

impl IdentityGlobal {
    pub(crate) fn new() -> Self {
        Self(info(
            "identity-global",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`@@IDENTITY` is read, which may return an identity made by a trigger",
        ))
    }
}

impl Default for IdentityGlobal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdentityGlobal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for reference in cx.nodes_of(VARIABLE_REF) {
            if !reference.text().eq_ignore_ascii_case(b"@@identity") {
                continue;
            }
            let range = reference.text_range();
            let edit =
                Edit { span: Span::new(range.start, range.end), replacement: "SCOPE_IDENTITY()".to_owned() };
            super::report(
                cx,
                reference,
                "`@@IDENTITY` may return an identity made by a trigger; use `SCOPE_IDENTITY()`",
            )
            .fix(Applicability::Unsafe, "write `SCOPE_IDENTITY()`", vec![edit])
            .emit();
        }
    }
}
