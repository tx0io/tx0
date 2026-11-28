use tx0_c::kind::{ARG_LIST, ASSIGN_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;

/// `process(n = next())`: the call both passes a value and changes a variable, and a
/// reader looking for where `n` changes does not look inside the arguments.
pub(crate) struct AssignmentInArgument(RuleInfo);

impl AssignmentInArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "assignment-in-argument",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an argument of a call is an assignment",
        ))
    }
}

impl Default for AssignmentInArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssignmentInArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> =
            cx.nodes_of(ASSIGN_EXPR).filter(|e| e.parent().is_some_and(|p| p.kind() == ARG_LIST)).collect();
        for expr in found {
            if super::as_written(&scopes, expr) {
                cx.report(expr, "this argument also assigns a variable").emit();
            }
        }
    }
}
