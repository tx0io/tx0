use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE, LITERAL, TRUE_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, news_of, string_value};
use crate::syntax::unparen;

/// Two settings of JNDI's LDAP client make a directory dangerous to talk to: a search with
/// its returning-object flag set, as `new SearchControls(scope, limit, time, attrs, true,
/// deref)` or `setReturningObjFlag(true)`, turns entries into Java objects and so runs
/// deserialization on what the server sends; and the authentication `"none"` connects
/// without credentials, so anyone can read or write what anonymous access allows.
pub(crate) struct LdapUnsafeOptions(RuleInfo);

impl LdapUnsafeOptions {
    pub(crate) fn new() -> Self {
        Self(info(
            "ldap-unsafe-options",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-502", "cwe-287"],
            "an LDAP search turns entries into objects, or a connection binds anonymously",
        ))
    }
}

impl Default for LdapUnsafeOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LdapUnsafeOptions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR, tx0_java::kind::METHOD_CALL]).tokens(&[
            "SearchControls",
            "setReturningObjFlag",
            "put",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in news_of(cx, &["SearchControls"]) {
            let class = expr.child(CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token);
            let returns_objects = class.is_some_and(|c| c.text() == b"SearchControls")
                && expr
                    .child(ARG_LIST)
                    .is_some_and(|a| a.children().count() == 6 && a.children().nth(4).is_some_and(is_true));
            if returns_objects {
                found.push((expr, "this search turns directory entries into Java objects"));
            }
        }
        for (node, call) in calls_named(cx, &["setReturningObjFlag", "put"]) {
            if call.named("setReturningObjFlag") {
                if call.arguments().next().is_some_and(is_true) {
                    found.push((node, "this search turns directory entries into Java objects"));
                }
                continue;
            }
            let mut args = call.arguments();
            let (Some(key), Some(value), None) = (args.next(), args.next(), args.next()) else { continue };
            let authentication =
                unparen(key).last_token().is_some_and(|t| t.text() == b"SECURITY_AUTHENTICATION")
                    || string_value(key).as_deref() == Some("java.naming.security.authentication");
            if authentication && string_value(value).is_some_and(|v| v.eq_ignore_ascii_case("none")) {
                found.push((node, "this LDAP connection binds without credentials"));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

fn is_true(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == TRUE_KW)
}
