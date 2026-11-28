use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, DICT_EXPR, NAME, RETURN_STMT, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::callee_last;
use crate::defs::own_nodes;
use crate::web::{Framework, route_call};

use super::info;

/// The value a function registered with `@app.errorhandler(404)` returns becomes the response
/// as it is; a bare template or string is sent with status 200, which tells clients and caches
/// that the request succeeded. Returning `(body, 404)` keeps the status. Returns of tuples,
/// of responses built by a call, and of the caught error itself are left alone.
pub(crate) struct ErrorPageSentAsOk(RuleInfo);

impl ErrorPageSentAsOk {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-page-sent-as-ok",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Flask error handler returns a body without a status code, so the error is answered with `200 OK`",
        ))
    }
}

impl Default for ErrorPageSentAsOk {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorPageSentAsOk {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("errorhandler") {
            return;
        }
        let flask = crate::web::frameworks(cx).contains(&Framework::Flask);
        if !flask {
            return;
        }
        for def in cx.nodes_of(tx0_python::kind::FUNCTION_DEF) {
            let handler = def
                .children()
                .filter(|c| c.kind() == tx0_python::kind::DECORATOR)
                .filter_map(route_call)
                .any(|(_, m)| m == b"errorhandler");
            if !handler {
                continue;
            }
            for stmt in own_nodes(def).filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child() else { continue };
                let bare = value.kind() == STRING_LIT
                    || value.kind() == DICT_EXPR
                    || value.kind() == CALL_EXPR
                        && matches!(callee_last(value), Some(b"render_template" | b"jsonify"));
                if bare && value.kind() != NAME {
                    cx.report(value, "this error response goes out with status 200; return `(body, status)`")
                        .emit();
                }
            }
        }
    }
}
