use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, shape};
use crate::scope::{BindingKind, Scopes};

/// A parameter that is assigned a new value no longer holds what the caller passed, so a
/// reader of the later code has to track both meanings under one name. In sloppy scripts
/// it also changes `arguments`. A new local variable keeps the two apart.
///
/// Every assignment, compound assignment, `++`, `--` and destructuring target that writes
/// a parameter counts, in the function or in a nested one.
pub(crate) struct ParameterReassigned(RuleInfo);

impl ParameterReassigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-reassigned",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function body gives one of its parameters a new value",
        ))
    }
}

impl Default for ParameterReassigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterReassigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if !scopes.bindings(var).all(|b| b.kind == BindingKind::Parameter) {
                continue;
            }
            found.extend(scopes.references(var).filter(|r| r.access.writes()).map(|r| r.token));
        }
        found.sort_by_key(|t| t.text_range().start);
        for token in found {
            let message =
                format!("the parameter `{}` is assigned a new value", String::from_utf8_lossy(token.text()));
            cx.report_span(shape::span_of(token), crate::symbol(token.parent()), message).emit();
        }
    }
}
