use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes, is_assignment_target};

/// A variable that is assigned but never read: the values computed for it are lost, which
/// often means the code that should use it is missing or reads another variable.
pub(crate) struct UnreadVariable(RuleInfo);

impl UnreadVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "unread-variable",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local variable is assigned but its value is never read",
        ))
    }
}

impl Default for UnreadVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreadVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in scopes.decls().iter().filter(|d| d.kind == DeclKind::Local) {
            let references = scopes.references(decl);
            if !references.is_empty() && references.iter().all(|r| is_assignment_target(*r)) {
                let name = String::from_utf8_lossy(decl.name.text()).into_owned();
                super::report(cx, decl.node, format!("`{name}` is assigned but never read")).emit();
            }
        }
    }
}
