use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, MODULE, NAME};
use tx0_rule::{Context, Rule};

use super::info;

/// pytest loads plugins named in `pytest_plugins` of the root `conftest.py`; setting the
/// variable in test modules or nested conftest files is deprecated and makes plugin loading
/// depend on which tests are collected.
pub(crate) struct PluginsOutsideConftest(RuleInfo);

impl PluginsOutsideConftest {
    pub(crate) fn new() -> Self {
        Self(info(
            "plugins-outside-conftest",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "`pytest_plugins` is set in a module that is not a `conftest.py`, where pytest no longer reads it reliably",
        ))
    }
}

impl Default for PluginsOutsideConftest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PluginsOutsideConftest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("pytest_plugins") || cx.path().ends_with("conftest.py") {
            return;
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let Some(target) = stmt.first_child().filter(|t| t.kind() == NAME) else { continue };
            if target.text() == b"pytest_plugins" {
                cx.report(
                    target,
                    "`pytest_plugins` is read from the root `conftest.py`, not from this module",
                )
                .emit();
            }
        }
    }
}
