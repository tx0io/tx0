use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CLASS_DEF;
use tx0_rule::{Context, Rule, Triggers};

use crate::metrics::{docstring, name_span};
use crate::naming::is_public;

use super::info;

/// A class docstring says what its objects stand for; `help()` and documentation tools show
/// it. Checked are classes whose name and enclosing classes do not start with an underscore,
/// defined at module level or in another class. Stubs and test files are not checked.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct UndocumentedClass(RuleInfo);

impl UndocumentedClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "undocumented-class",
            Tier::All,
            Level::Note,
            &["style"],
            "a public class has no docstring",
        ))
    }
}

impl Default for UndocumentedClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndocumentedClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        if crate::naming::is_stub(cx.path()) || cx.in_test_file() {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            if !is_public(class) || docstring(class).is_some() {
                continue;
            }
            let span = name_span(class);
            cx.report_span(span, crate::symbol(class), "this public class has no docstring").emit();
        }
    }
}
