use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes};

/// A parameter that the routine never reads makes callers pass a value for nothing. It may
/// be kept for compatibility, which a comment can say; otherwise it can go.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a routine never uses one of its parameters",
        ))
    }
}

impl Default for UnusedParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in scopes.decls().iter().filter(|d| d.kind == DeclKind::Parameter) {
            if scopes.references(decl).is_empty() {
                let name = String::from_utf8_lossy(decl.name.text()).into_owned();
                super::report(cx, decl.node, format!("the parameter `{name}` is never used")).emit();
            }
        }
    }
}
