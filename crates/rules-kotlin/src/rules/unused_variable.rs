use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::scope::VarKind;
use crate::syntax::*;

/// A local `val` or `var` that nothing reads is dead code, or a sign that the value was meant
/// to be used and was not. The compiler warns about it too. Names that start with `_` or
/// `ignored`, and variables whose initializer is a lambda or object passed nowhere, are
/// reported too, while `_` itself is left alone.
pub(crate) struct UnusedVariable(RuleInfo);

impl UnusedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-variable",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local variable is declared and never read",
        ))
    }
}

impl Default for UnusedVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for var in scopes.vars() {
            if var.kind != VarKind::Local
                || !var.reads.is_empty()
                || var.name.starts_with('_')
                || var.name.starts_with("ignored")
            {
                continue;
            }
            let decl = scopes.node(var.decl);
            let at = decl.child(NAME).unwrap_or(decl);
            // A delegate may do its work when created, as Gradle's `by getting` does.
            if recovered(decl) || decl.child(PROPERTY_DELEGATE).is_some() {
                continue;
            }
            cx.report(at, format!("`{}` is never read", var.name)).emit();
        }
    }
}
