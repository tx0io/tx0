use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG_LIST, ASSIGN_EXPR, OBJECT_CREATION};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{is_string_literal, operation, unparen};
use crate::types::{type_child, type_text};

use super::info;

/// A directory filter assembled from input lets the input change the search: `*)(uid=*`
/// matches every entry. Escaping the special characters of RFC 4515 in the inserted value
/// keeps it data. The rule reports a `DirectorySearcher` created with such a filter, and
/// assignments of such a filter to a `Filter` property.
pub(crate) struct LdapFilterFromStrings(RuleInfo);

impl LdapFilterFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "ldap-filter-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-90"],
            "an LDAP search filter is built by concatenating or interpolating values",
        ))
    }
}

impl Default for LdapFilterFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LdapFilterFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Filter", "DirectorySearcher"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            if !type_child(new).map(type_text).is_some_and(|t| t.ends_with("DirectorySearcher")) {
                continue;
            }
            let Some(filter) = new
                .child(ARG_LIST)
                .and_then(|a| a.children().nth(1).or_else(|| a.children().next()))
                .and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            if built(filter) {
                cx.report(filter, "the LDAP filter is built from values")
                    .note("escape the inserted values")
                    .emit();
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator == "="
                && op.left.text().ends_with(b".Filter")
                && built(op.right)
                && op.right.text().contains(&b'(')
            {
                cx.report(op.right, "the LDAP filter is built from values")
                    .note("escape the inserted values")
                    .emit();
            }
        }
    }
}

fn built(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == tx0_csharp::kind::INTERPOLATED_STRING {
        return expr.children().any(|c| c.kind() == tx0_csharp::kind::INTERPOLATION);
    }
    operation(expr).is_some_and(|op| {
        op.operator == "+"
            && (is_string_literal(unparen(op.left))
                || is_string_literal(unparen(op.right))
                || built(op.left)
                || built(op.right))
            && !(is_string_literal(unparen(op.left)) && is_string_literal(unparen(op.right)))
    })
}
