use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::STRING_LIT;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::api::{Args, calls_named, keyword};
use crate::syntax::{string_value, unparen};
use crate::web::{Framework, routes};

use super::info;

/// A view that changes state on POST but also answers GET can often be triggered by a link or
/// an image tag, and protections against cross-site requests usually skip GET. Separate
/// handlers, or one method per route, keep reads safe. Checked are Flask's `methods=` and
/// Django's `require_http_methods`.
pub(crate) struct RouteMixesSafeAndUnsafeMethods(RuleInfo);

impl RouteMixesSafeAndUnsafeMethods {
    pub(crate) fn new() -> Self {
        Self(info(
            "route-mixes-safe-and-unsafe-methods",
            Tier::Strict,
            Level::Note,
            &["security", "cwe-352"],
            "one view accepts both a read method such as GET and a write method such as POST",
        ))
    }
}

impl Default for RouteMixesSafeAndUnsafeMethods {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RouteMixesSafeAndUnsafeMethods {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut lists: Vec<SyntaxNode<'_>> = Vec::new();
        if cx.text().contains("methods") {
            for route in routes(cx) {
                if route.framework == Framework::Flask && route.method == b"route" {
                    lists.extend(keyword(route.call, b"methods"));
                }
            }
        }
        if cx.text().contains("require_http_methods") {
            let mut scopes = None;
            for (call, _) in
                calls_named(cx, &mut scopes, &["django.views.decorators.http.require_http_methods"])
            {
                lists.extend(Args::of(call).and_then(|a| a.get(0, "request_method_list")));
            }
        }
        for list in lists {
            let list = unparen(list);
            let names: Vec<Vec<u8>> = list
                .children()
                .filter(|m| m.kind() == STRING_LIT)
                .filter_map(|m| string_value(m).map(|v| v.value.to_ascii_uppercase()))
                .collect();
            let safe = names.iter().any(|n| matches!(n.as_slice(), b"GET" | b"HEAD"));
            let unsafe_ =
                names.iter().any(|n| matches!(n.as_slice(), b"POST" | b"PUT" | b"PATCH" | b"DELETE"));
            if safe && unsafe_ {
                cx.report(list, "this view answers both reading and writing methods").emit();
            }
        }
    }
}
