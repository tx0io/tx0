use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{RequestValues, Web};
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, method_call};

/// `w.Header().Set("Access-Control-Allow-Origin", "*")`: every web site may read the
/// responses of this server from its visitors' browsers. Copying the request's `Origin`
/// into the header is the same, and with `Access-Control-Allow-Credentials` it lets any
/// site act with the visitor's cookies. A fixed list of trusted origins limits who reads
/// the responses.
///
/// Reported is a `Set` or `Add` of the header `Access-Control-Allow-Origin`, in any case,
/// to the constant `*` or to a value taken from the request, in a file that imports
/// `net/http` or a web framework of the pack.
pub(crate) struct CorsAnyOrigin(RuleInfo);

impl CorsAnyOrigin {
    pub(crate) fn new() -> Self {
        Self(info(
            "cors-any-origin",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-942"],
            "a response allows every origin, or the origin the request names, to read it",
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

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !cx.text().to_ascii_lowercase().contains("access-control-allow-origin")
            || (!scope::imports(tree, b"net/http") && !Web::of(tree).any())
        {
            return;
        }
        let scopes = Scopes::of(cx);
        let values = RequestValues::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, b"Set" | b"Add" | b"Header")) = method_call(call) else { continue };
            let [name, value] = arguments(call)[..] else { continue };
            let Some(name) = scopes.constant_string(name) else { continue };
            if !name.eq_ignore_ascii_case(b"access-control-allow-origin") {
                continue;
            }
            let message = if scopes.constant_string(value).as_deref() == Some(b"*") {
                "every origin may read this response"
            } else if values.holds(&scopes, value) {
                "the origin named by the request may read this response, which is every origin"
            } else {
                continue;
            };
            cx.report(value, message).note("allow only origins from a fixed list").emit();
        }
    }
}
