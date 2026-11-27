use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{FUNCTION_DEF, IDENT, PARAM, PARAMETERS};
use tx0_rule::{Context, Rule};

use crate::naming::{decorator_names, enclosing_class};

use super::info;

/// A class method receives the class as its first argument, and by convention calls it
/// `cls`, which also keeps it apart from `self`. Checked are methods marked `@classmethod` and
/// `__new__`, `__init_subclass__` and `__class_getitem__`, which Python passes the class on
/// its own. In metaclasses the names `mcs`, `mcls` and `metacls` are accepted too. Stubs are not checked.
pub(crate) struct ClassmethodFirstParameter(RuleInfo);

impl ClassmethodFirstParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "classmethod-first-parameter",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a class method's first parameter, which receives the class, is not named `cls`",
        ))
    }
}

impl Default for ClassmethodFirstParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassmethodFirstParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        for function in cx.nodes_of(FUNCTION_DEF) {
            if enclosing_class(function).is_none() {
                continue;
            }
            let Some(name) = function.child_token(IDENT) else { continue };
            let implicit = matches!(name.text(), b"__new__" | b"__init_subclass__" | b"__class_getitem__");
            if !implicit && !decorator_names(function).any(|d| d == b"classmethod") {
                continue;
            }
            let Some(param) = function.child(PARAMETERS).and_then(|p| p.children().next()) else { continue };
            if param.kind() != PARAM {
                continue;
            }
            let Some(first) = param.child_token(IDENT) else { continue };
            if matches!(first.text(), b"cls" | b"mcs" | b"mcls" | b"metacls" | b"_cls") {
                continue;
            }
            let text = String::from_utf8_lossy(first.text()).into_owned();
            let range = first.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(function),
                format!("the first parameter `{text}` receives the class and is usually named `cls`"),
            )
            .emit();
        }
    }
}
