use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::http::status_code;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `http.Redirect(w, r, "/login", http.StatusOK)`: a browser follows a `Location` header
/// only with a status from 300 to 399, so with any other code the client stays on a page
/// that shows the short body `Redirect` writes. `http.StatusFound`, `StatusSeeOther` or
/// `StatusTemporaryRedirect` was meant.
///
/// Reported is a call of `http.Redirect` whose code is an integer literal or a `Status`
/// constant of `net/http` outside 300 to 399.
pub(crate) struct RedirectStatusNot3xx(RuleInfo);

impl RedirectStatusNot3xx {
    pub(crate) fn new() -> Self {
        Self(info(
            "redirect-status-not-3xx",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`http.Redirect` is given a status code that does not redirect",
        ))
    }
}

impl Default for RedirectStatusNot3xx {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedirectStatusNot3xx {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"net/http", b"Redirect")) {
                continue;
            }
            let Some(&code) = arguments(call).get(3) else { continue };
            let Some(value) = status_code(&scopes, code) else { continue };
            if !(300..400).contains(&value) {
                cx.report(code, format!("a redirect with status {value} is not followed by browsers"))
                    .note("use a status from 300 to 399, such as `http.StatusFound`")
                    .emit();
            }
        }
    }
}
