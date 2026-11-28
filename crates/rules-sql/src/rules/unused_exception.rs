use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes};

/// An exception, or MySQL condition, that is declared and never raised or handled.
pub(crate) struct UnusedException(RuleInfo);

impl UnusedException {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-exception",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an exception is declared but never raised or handled",
        ))
    }
}

impl Default for UnusedException {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in scopes.decls().iter().filter(|d| d.kind == DeclKind::Exception) {
            if scopes.references(decl).is_empty() {
                let name = String::from_utf8_lossy(decl.name.text()).into_owned();
                super::report(cx, decl.node, format!("the exception `{name}` is never raised or handled"))
                    .emit();
            }
        }
    }
}
