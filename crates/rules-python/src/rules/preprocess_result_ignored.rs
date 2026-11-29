use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, EXPR_STMT};
use tx0_rule::{Context, Rule};

use crate::api::method_call;

use super::info;

/// `before_request` handlers can end a request early by returning a response, and
/// `preprocess_request()` hands that response back. Code that calls it by hand, as in tests or
/// custom dispatch, must return the value when it is not `None`; dropping it runs the view
/// the handler meant to block.
pub(crate) struct PreprocessResultIgnored(RuleInfo);

impl PreprocessResultIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "preprocess-result-ignored",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the value of Flask's `preprocess_request()` is dropped, though a non-`None` value is the response that must be sent",
        ))
    }
}

impl Default for PreprocessResultIgnored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PreprocessResultIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("preprocess_request") || !crate::api::imports_package(cx, "flask") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(method_call(call), Some((_, b"preprocess_request"))) {
                continue;
            }
            if call.parent().is_some_and(|p| p.kind() == EXPR_STMT) {
                cx.report(call, "a response returned by a `before_request` handler is dropped here").emit();
            }
        }
    }
}
