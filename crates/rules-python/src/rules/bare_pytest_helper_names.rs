use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DOTTED_NAME, IDENT, IMPORT_ALIAS, IMPORT_FROM_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// `from pytest import raises, fixture` makes call sites look like local helpers;
/// `import pytest` and `pytest.raises` say where they come from. Imports of pytest's types,
/// which annotate fixtures, are left alone.
pub(crate) struct BarePytestHelperNames(RuleInfo);

impl BarePytestHelperNames {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-pytest-helper-names",
            Tier::Strict,
            Level::Note,
            &["style"],
            "names are imported from `pytest` one by one, where `pytest.raises` and `pytest.fixture` read as pytest's at the call",
        ))
    }
}

impl Default for BarePytestHelperNames {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BarePytestHelperNames {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("from pytest import") {
            return;
        }
        for stmt in cx.nodes_of(IMPORT_FROM_STMT) {
            if stmt.child(DOTTED_NAME).is_none_or(|m| m.text() != b"pytest") {
                continue;
            }
            let functions = stmt.children().filter(|a| a.kind() == IMPORT_ALIAS).any(|alias| {
                alias
                    .child_token(IDENT)
                    .and_then(|n| n.text().first().copied())
                    .is_some_and(|c| c.is_ascii_lowercase())
            });
            if functions {
                cx.report(stmt, "import `pytest` and use its functions through it").emit();
            }
        }
    }
}
