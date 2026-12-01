use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::defs::decorator_names;
use crate::metrics::{docstring, name_span};
use crate::naming::is_public;

use super::info;

/// A docstring says what a function does, what it expects and what it returns; `help()`,
/// editors and documentation tools show it. Checked are functions and methods whose name and
/// enclosing classes do not start with an underscore, at module level or in a class. Special
/// methods such as `__init__`, overloads, property setters and deleters, and methods marked
/// `@override`, which the documentation of the method they replace covers, are not checked,
/// and neither are stubs and test files.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct UndocumentedFunction(RuleInfo);

impl UndocumentedFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "undocumented-function",
            Tier::All,
            Level::Note,
            &["style"],
            "a public function or method has no docstring",
        ))
    }
}

impl Default for UndocumentedFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndocumentedFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        if crate::naming::is_stub(cx.path()) || cx.in_test_file() {
            return;
        }
        for function in cx.nodes_of(FUNCTION_DEF) {
            if !is_public(function) || docstring(function).is_some() {
                continue;
            }
            if function.child_token(IDENT).is_some_and(|n| n.text().starts_with(b"__")) {
                continue;
            }
            if decorator_names(function)
                .any(|d| matches!(d, b"overload" | b"override" | b"setter" | b"deleter"))
            {
                continue;
            }
            let span = name_span(function);
            cx.report_span(span, crate::symbol(function), "this public function has no docstring").emit();
        }
    }
}
