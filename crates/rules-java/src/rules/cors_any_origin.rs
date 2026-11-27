use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ANNOTATION, ANNOTATION_ARGS, ELEMENT_VALUE_PAIR, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{annotation_name, calls_named, string_value};

/// Allowing the origin `*` lets scripts on every web site read the responses of this
/// server, so data meant for the server's own pages reaches any page a user visits.
///
/// Reported: the origin `"*"` given to `addAllowedOrigin`, `setAllowedOrigins`,
/// `allowedOrigins` or `allowedOriginPatterns` of Spring's CORS configuration, to
/// `@CrossOrigin`, or set as the header `Access-Control-Allow-Origin`.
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

const METHODS: [&str; 7] = [
    "addAllowedOrigin",
    "addAllowedOriginPattern",
    "setAllowedOrigins",
    "setAllowedOriginPatterns",
    "allowedOrigins",
    "allowedOriginPatterns",
    "setHeader",
];

impl Rule for CorsAnyOrigin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &METHODS) {
            let header = call.named("setHeader") || call.named("addHeader");
            let star = if header {
                let mut args = call.arguments();
                let name = args.next().and_then(string_value);
                name.is_some_and(|n| n.eq_ignore_ascii_case("Access-Control-Allow-Origin"))
                    && args.next().and_then(string_value).as_deref() == Some("*")
            } else {
                any_star(call.args)
            };
            if star {
                found.push(node);
            }
        }
        for (node, call) in calls_named(cx, &["addHeader"]) {
            let mut args = call.arguments();
            let name = args.next().and_then(string_value);
            if name.is_some_and(|n| n.eq_ignore_ascii_case("Access-Control-Allow-Origin"))
                && args.next().and_then(string_value).as_deref() == Some("*")
            {
                found.push(node);
            }
        }
        for annotation in cx.nodes_of(ANNOTATION) {
            if annotation_name(annotation) != Some("CrossOrigin") {
                continue;
            }
            let Some(args) = annotation.child(ANNOTATION_ARGS) else { continue };
            let origins = args.children().any(|c| {
                if c.kind() == ELEMENT_VALUE_PAIR {
                    let key = c.first_token().map(tx0_syntax::SyntaxToken::text);
                    (key == Some(b"origins") || key == Some(b"value") || key == Some(b"originPatterns"))
                        && any_star(c)
                } else {
                    any_star(c)
                }
            });
            if origins {
                found.push(annotation);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for node in found {
            cx.report(node, "every origin is allowed to read responses across sites")
                .note("listing the origins of the sites that need access keeps others out")
                .emit();
        }
    }
}

/// Whether a node holds the string literal `"*"`.
fn any_star(node: SyntaxNode<'_>) -> bool {
    std::iter::once(node)
        .chain(node.descendants())
        .filter(|d| d.kind() == LITERAL)
        .any(|l| string_value(l).as_deref() == Some("*"))
}
