use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, DECORATOR, FALSE_KW, LITERAL, NAME, STRING_LIT, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::syntax::string_value;

use super::info;

/// Without a CSRF token, any site a logged-in user visits can make the browser send requests
/// to this one with the user's cookies, and the server cannot tell them from real ones.
/// Reported are views marked `@csrf_exempt`, and the settings `WTF_CSRF_ENABLED = False`
/// and `WTF_CSRF_CHECK_DEFAULT = False`, also as `app.config[...]` assignments. Endpoints
/// called only by other servers, such as webhooks, often need the exemption; it should then
/// check a signature instead.
pub(crate) struct CsrfCheckOff(RuleInfo);

impl CsrfCheckOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "csrf-check-off",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-352"],
            "protection against cross-site request forgery is turned off for a view or an application",
        ))
    }
}

impl Default for CsrfCheckOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CsrfCheckOff {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECORATOR, ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, &str)> = Vec::new();
        for decorator in cx.nodes_of(DECORATOR) {
            let Some(expr) = decorator.first_child() else { continue };
            let text = expr.text();
            if text == b"csrf_exempt" || text.ends_with(b".csrf_exempt") {
                found.push((expr, "this view accepts requests without a CSRF token"));
            }
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            let [target, value] = parts.as_slice() else { continue };
            let name: Option<Vec<u8>> = if target.kind() == NAME {
                Some(target.text().to_vec())
            } else if target.kind() == SUBSCRIPT_EXPR {
                target
                    .children()
                    .nth(1)
                    .filter(|k| k.kind() == STRING_LIT)
                    .and_then(string_value)
                    .map(|v| v.value)
            } else {
                None
            };
            let off = value.kind() == LITERAL && value.first_token().is_some_and(|t| t.kind() == FALSE_KW);
            if off && name.is_some_and(|n| n == b"WTF_CSRF_ENABLED" || n == b"WTF_CSRF_CHECK_DEFAULT") {
                found.push((stmt, "this setting turns off CSRF protection"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
