use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARROW, FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::defs::decorator_names;
use crate::metrics::name_span;
use crate::naming::is_public;

use super::info;

/// Without a return annotation, type checkers infer the result or treat it as unknown, and
/// callers have to read the body to learn what comes back. Checked are public functions and
/// methods, as `undocumented-function` defines them; `__init__` and other special methods,
/// overloads, setters and functions marked `@override` are not, and neither are stubs and
/// test files.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct MissingReturnAnnotation(RuleInfo);

impl MissingReturnAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-return-annotation",
            Tier::All,
            Level::Note,
            &["style"],
            "a public function has no return annotation",
        ))
    }
}

impl Default for MissingReturnAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingReturnAnnotation {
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
            if function.child_token(ARROW).is_some() || !is_public(function) {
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
            cx.report_span(
                span,
                crate::symbol(function),
                "this public function does not say what it returns",
            )
            .emit();
        }
    }
}
