use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{IMPORT_ALIAS, IMPORT_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// PEP 8 puts each `import` of a module on its own line, which keeps diffs and sorting
/// simple. `from module import a, b` is not affected.
pub(crate) struct MultipleImportsPerLine(RuleInfo);

impl MultipleImportsPerLine {
    pub(crate) fn new() -> Self {
        Self(info(
            "multiple-imports-per-line",
            Tier::Strict,
            Level::Note,
            &["style"],
            "one `import` statement imports several modules",
        ))
    }
}

impl Default for MultipleImportsPerLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MultipleImportsPerLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IMPORT_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IMPORT_STMT) {
            if stmt.children().filter(|a| a.kind() == IMPORT_ALIAS).count() > 1 {
                cx.report(stmt, "this statement imports several modules; one per line keeps them apart")
                    .emit();
            }
        }
    }
}
