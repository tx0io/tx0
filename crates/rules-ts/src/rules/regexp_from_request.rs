use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, NAME_REF, NEW_EXPR};

use super::{calls, info};
use crate::scope::Scopes;

/// `new RegExp(req.query.search)`: a pattern written by the client can be one that takes
/// exponential time on a short input, as `(a+)+$`, and block the server's only thread for
/// every request (CWE-400, CWE-1333). It also matches more than meant, since `.` or `.*`
/// are patterns too. Escaping the text first, or searching with `includes`, keeps it text.
///
/// Reported are `RegExp` calls and constructions whose pattern is a value of the body,
/// query, parameters, headers or cookies of a request (`req`, `request` or
/// `ctx.request`), as it is or through a `const` that holds it, as `const { q } =
/// req.query`.
pub(crate) struct RegexpFromRequest(RuleInfo);

impl RegexpFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "regexp-from-request",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-400", "cwe-1333"],
            "a regular expression is compiled from a value of an HTTP request",
        ))
    }
}

impl Default for RegexpFromRequest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexpFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, NEW_EXPR]).text(&["RegExp"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["RegExp"]) {
            if calls::callee(call).is_none_or(|c| c.kind() != NAME_REF) {
                continue;
            }
            let Some(pattern) = calls::args(call).first().copied() else { continue };
            if calls::request_part(&scopes, pattern, 0).is_some() {
                found.push(pattern);
            }
        }
        for pattern in found {
            cx.report(pattern, "this pattern comes from the request, so a client chooses what it matches and how long it takes")
                .note("escape the text for a regular expression first, or search with `includes`")
                .emit();
        }
    }
}
