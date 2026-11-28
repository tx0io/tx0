use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::http::response_writer;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, int_value, method_call};

/// `w.WriteHeader(20)`: `net/http` accepts only three-digit status codes and panics on any
/// other, so the handler fails instead of answering. A digit is missing or too many.
///
/// Reported is a call of `WriteHeader` on a parameter declared as `http.ResponseWriter`
/// whose argument is an integer literal below 100 or above 999.
pub(crate) struct InvalidStatusCode(RuleInfo);

impl InvalidStatusCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-status-code",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a response is given a status code that does not have three digits, which panics",
        ))
    }
}

impl Default for InvalidStatusCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvalidStatusCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((writer, b"WriteHeader")) = method_call(call) else { continue };
            let [code] = arguments(call)[..] else { continue };
            let Some(value) = int_value(code) else { continue };
            if (100..=999).contains(&value) || !response_writer(&scopes, writer) {
                continue;
            }
            cx.report(code, format!("status code {value} does not have three digits; `WriteHeader` panics"))
                .emit();
        }
    }
}
