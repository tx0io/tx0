use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes};

/// A cursor that is declared and never opened or looped over: its query never runs, so
/// either the declaration is left over or the code that should use it is missing.
pub(crate) struct UnusedCursor(RuleInfo);

impl UnusedCursor {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-cursor",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a cursor is declared but never used",
        ))
    }
}

impl Default for UnusedCursor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedCursor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in scopes.decls().iter().filter(|d| d.kind == DeclKind::Cursor) {
            if scopes.references(decl).is_empty() {
                let name = String::from_utf8_lossy(decl.name.text()).into_owned();
                super::report(cx, decl.node, format!("the cursor `{name}` is never used")).emit();
            }
        }
    }
}
