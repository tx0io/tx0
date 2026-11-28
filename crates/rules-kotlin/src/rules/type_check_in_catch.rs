use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `catch (e: Exception) { if (e is IOException) ... }` sorts exceptions by hand. A `catch`
/// clause per type says the same, and does not catch the types nobody handles.
pub(crate) struct TypeCheckInCatch(RuleInfo);

impl TypeCheckInCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-check-in-catch",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `catch` block tests the type of the caught exception, which separate `catch` clauses express directly",
        ))
    }
}

impl Default for TypeCheckInCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeCheckInCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause.child(PARAM) else { continue };
            let Some(name) = param.child(NAME).map(text) else { continue };
            let Some(body) = clause.child(BLOCK) else { continue };
            let tested = statements(body).into_iter().find(|s| {
                let check = match s.kind() {
                    IF_EXPR => if_condition(*s).map(unparen),
                    _ => None,
                };
                check.is_some_and(|c| {
                    c.kind() == IS_EXPR
                        && c.first_child().is_some_and(|v| v.kind() == NAME_REF && text(v) == name)
                })
            });
            let Some(tested) = tested else { continue };
            cx.report(tested, format!("the type of `{name}` is tested inside `catch`"))
                .note("catch each type in a clause of its own")
                .emit();
        }
    }
}
