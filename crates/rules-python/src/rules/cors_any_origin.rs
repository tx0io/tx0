use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, CALL_EXPR, LIST_EXPR, LITERAL, NAME, STRING_LIT, SUBSCRIPT_EXPR, TRUE_KW, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::api::{arguments, has_unpacked_keywords, keyword};
use crate::scope::Scopes;
use crate::syntax::string_value;

use super::info;

/// Allowing every origin lets any web site read the responses of this one in its visitors'
/// browsers, with their cookies if credentials are allowed too. Reported are `CORS(app)`
/// from `flask_cors` without `origins`, `CORSMiddleware` and `CORS` given `"*"` as
/// `allow_origins` or `origins`, the Django settings `CORS_ALLOW_ALL_ORIGINS = True` and
/// `CORS_ORIGIN_ALLOW_ALL = True`, and a header `Access-Control-Allow-Origin` set to `"*"`.
pub(crate) struct CorsAnyOrigin(RuleInfo);

impl CorsAnyOrigin {
    pub(crate) fn new() -> Self {
        Self(info(
            "cors-any-origin",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-942"],
            "cross-origin requests are allowed from every origin",
        ))
    }
}

impl Default for CorsAnyOrigin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CorsAnyOrigin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let mut found: Vec<(SyntaxNode<'_>, &str)> = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            let middleware = callee.text().ends_with(b"add_middleware")
                && arguments(call).iter().any(|a| a.text().ends_with(b"CORSMiddleware"));
            if !callee.text().ends_with(b"CORS") && !middleware {
                continue;
            }
            let any = ["allow_origins", "origins"]
                .iter()
                .find_map(|k| keyword(call, k.as_bytes()))
                .is_some_and(is_star);
            if any {
                found.push((call, "every origin may read the responses"));
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if crate::api::callee(scopes, call).as_deref() == Some("flask_cors.CORS")
                && keyword(call, b"origins").is_none()
                && keyword(call, b"resources").is_none()
                && !has_unpacked_keywords(call)
            {
                found.push((call, "`CORS(app)` without `origins` lets every origin read the responses"));
            }
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            let [target, value] = parts.as_slice() else { continue };
            let setting = target.kind() == NAME
                && matches!(target.text(), b"CORS_ALLOW_ALL_ORIGINS" | b"CORS_ORIGIN_ALLOW_ALL");
            let true_value =
                value.kind() == LITERAL && value.first_token().is_some_and(|t| t.kind() == TRUE_KW);
            if setting && true_value {
                found.push((stmt, "this setting lets every origin read the responses"));
                continue;
            }
            let header = target.kind() == SUBSCRIPT_EXPR
                && target.children().nth(1).is_some_and(|k| {
                    k.kind() == STRING_LIT
                        && string_value(k)
                            .is_some_and(|v| v.value.eq_ignore_ascii_case(b"access-control-allow-origin"))
                });
            if header && is_star(*value) {
                found.push((stmt, "this header lets every origin read the response"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether a value is `"*"` or a list or tuple holding it.
fn is_star(value: SyntaxNode<'_>) -> bool {
    let star = |v: SyntaxNode<'_>| v.kind() == STRING_LIT && string_value(v).is_some_and(|s| s.value == b"*");
    star(value) || ((value.kind() == LIST_EXPR || value.kind() == TUPLE_EXPR) && value.children().any(star))
}
