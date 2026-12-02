use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{COLON, DOUBLE_STAR_PARAM, FUNCTION_DEF, IDENT, PARAM, PARAMETERS, STAR_PARAM};
use tx0_rule::{Context, Rule, Triggers};

use crate::defs::{decorator_names, enclosing_class};
use crate::naming::is_public;

use super::info;

/// An annotated parameter tells callers and type checkers what to pass. Checked are the
/// parameters of public functions and methods, as `undocumented-function` defines them,
/// except `self` and `cls` of methods, parameters of functions marked `@override` or
/// `@overload`, stubs and test files. Each function is reported once, at its first
/// unannotated parameter.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct MissingParameterAnnotation(RuleInfo);

impl MissingParameterAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-parameter-annotation",
            Tier::All,
            Level::Note,
            &["style"],
            "a parameter of a public function has no annotation",
        ))
    }
}

impl Default for MissingParameterAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingParameterAnnotation {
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
            if !is_public(function)
                || decorator_names(function).any(|d| matches!(d, b"overload" | b"override" | b"setter"))
            {
                continue;
            }
            let Some(params) = function.child(PARAMETERS) else { continue };
            let method = enclosing_class(function).is_some()
                && !decorator_names(function).any(|d| d == b"staticmethod");
            let skip = usize::from(method);
            let missing = params
                .children()
                .filter(|p| [PARAM, STAR_PARAM, DOUBLE_STAR_PARAM].contains(&p.kind()))
                .skip(skip)
                .find(|p| p.child_token(COLON).is_none());
            let Some(param) = missing else { continue };
            let name = param
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            cx.report(param, format!("the parameter `{name}` of this public function has no annotation"))
                .emit();
        }
    }
}
