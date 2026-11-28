use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes};

/// A variable that is declared and never used is left over from an edit, or the code that
/// should use it is missing.
pub(crate) struct UnusedVariable(RuleInfo);

impl UnusedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-variable",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local variable is declared but never used",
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
        for decl in scopes.decls().iter().filter(|d| d.kind == DeclKind::Local) {
            // An initializer that calls something may be there for its effect.
            let effect = decl.node.descendants().any(|d| d.kind() == tx0_sql::kind::CALL_EXPR);
            if scopes.references(decl).is_empty() && !effect {
                let name = String::from_utf8_lossy(decl.name.text()).into_owned();
                super::report(cx, decl.node, format!("`{name}` is declared but never used")).emit();
            }
        }
    }
}
