use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use crate::metrics::docstring;

use super::info;

/// A docstring at the top of a module says what it is for; `help()`, documentation tools and
/// editors show it. Empty files, `__init__.py`, `__main__.py`, stubs and test files are not
/// checked. The finding is placed at the start of the file, so that code added above the first
/// line does not move it.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct UndocumentedModule(RuleInfo);

impl UndocumentedModule {
    pub(crate) fn new() -> Self {
        Self(info("undocumented-module", Tier::All, Level::Note, &["style"], "a module has no docstring"))
    }
}

impl Default for UndocumentedModule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndocumentedModule {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        let path = cx.path();
        let file = path.rsplit('/').next().unwrap_or("");
        if matches!(file, "__init__.py" | "__main__.py") || crate::naming::is_stub(path) || cx.in_test_file()
        {
            return;
        }
        let root = cx.tree().root();
        if docstring(root).is_some() {
            return;
        }
        if root.tokens().all(|t| t.text().is_empty()) {
            return;
        }
        cx.report_span(Span::new(0, 0), String::new(), "this module has no docstring").emit();
    }
}
