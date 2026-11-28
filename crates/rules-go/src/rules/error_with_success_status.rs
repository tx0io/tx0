use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::http::status_code;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `http.Error(w, "not found", http.StatusOK)`: the client receives the error message
/// with a status that says the request succeeded, so programs and caches take the message
/// for the content. An error status from 400 up was meant.
///
/// Reported is a call of `http.Error` whose code is an integer literal or a `Status`
/// constant of `net/http` below 400.
pub(crate) struct ErrorWithSuccessStatus(RuleInfo);

impl ErrorWithSuccessStatus {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-with-success-status",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`http.Error` sends its message with a status that is not an error",
        ))
    }
}

impl Default for ErrorWithSuccessStatus {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorWithSuccessStatus {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"net/http", b"Error")) {
                continue;
            }
            let Some(&code) = arguments(call).get(2) else { continue };
            let Some(value) = status_code(&scopes, code) else { continue };
            if value < 400 {
                cx.report(code, format!("the error is sent with status {value}, which is not an error"))
                    .note("use a status from 400 up, such as `http.StatusBadRequest`")
                    .emit();
            }
        }
    }
}
