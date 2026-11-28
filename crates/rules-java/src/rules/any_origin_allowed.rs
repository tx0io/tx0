use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ANNOTATION, ELEMENT_VALUE_PAIR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::strings::literal;
use crate::syntax::calls_named;

/// `response.setHeader("Access-Control-Allow-Origin", "*")`, `allowedOrigins("*")` and
/// `@CrossOrigin(origins = "*")`, and the same with origin patterns, let scripts of every
/// web site read the responses of this one in the visitor's browser (CWE-942). Naming the origins that need access keeps other
/// sites out.
pub(crate) struct AnyOriginAllowed(RuleInfo);

impl AnyOriginAllowed {
    pub(crate) fn new() -> Self {
        Self(info(
            "any-origin-allowed",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-942"],
            "cross-origin requests are allowed from every web site with `*`",
        ))
    }
}

impl Default for AnyOriginAllowed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AnyOriginAllowed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, ELEMENT_VALUE_PAIR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let names: Vec<&str> =
            ["setHeader", "addHeader", "header"].into_iter().chain(ORIGIN_SETTERS).collect();
        for (expr, call) in calls_named(cx, &names) {
            let args: Vec<_> = call.arguments().collect();
            let header = (call.named("setHeader") || call.named("addHeader") || call.named("header"))
                && args.len() == 2
                && literal(args[0]).is_some_and(|h| h.eq_ignore_ascii_case("Access-Control-Allow-Origin"))
                && literal(args[1]).as_deref() == Some("*");
            let origins = ORIGIN_SETTERS.iter().any(|m| call.named(m))
                && args.iter().any(|a| {
                    std::iter::once(*a).chain(a.descendants()).any(|n| literal(n).as_deref() == Some("*"))
                });
            if header || origins {
                found.push(expr);
            }
        }
        for pair in cx.nodes_of(ELEMENT_VALUE_PAIR) {
            let in_cross_origin = pair.ancestors().find(|a| a.kind() == ANNOTATION).is_some_and(|a| {
                a.child(tx0_java::kind::QUALIFIED_NAME).is_some_and(|q| q.text().ends_with(b"CrossOrigin"))
            });
            let origins = pair.first_token().is_some_and(|t| {
                t.text() == b"origins" || t.text() == b"originPatterns" || t.text() == b"value"
            });
            let star = pair.descendants().any(|n| literal(n).as_deref() == Some("*"));
            if in_cross_origin && origins && star {
                found.push(pair);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for node in found {
            cx.report(node, "every web site may read these responses")
                .note("name the origins that need access instead of `*`")
                .emit();
        }
    }
}

/// The methods of Spring's CORS configuration that take allowed origins.
const ORIGIN_SETTERS: [&str; 6] = [
    "allowedOrigins",
    "allowedOriginPatterns",
    "addAllowedOrigin",
    "addAllowedOriginPattern",
    "setAllowedOrigins",
    "setAllowedOriginPatterns",
];
