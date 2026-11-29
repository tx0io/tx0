use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ACCESSOR, ARROW_BODY, PROPERTY_DECL, THROW_EXPR, THROW_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{enclosing_body, report_token};
use crate::types::{type_child, type_text};

use super::info;

/// Reading a property looks like reading a field: debuggers evaluate getters to show objects,
/// serializers and data binding read them all, and callers do not expect a read to fail. A
/// getter that throws breaks those uses. `InvalidOperationException`,
/// `ObjectDisposedException`, `NotSupportedException`, `NotImplementedException` and
/// `UnreachableException` say that the object is in no state to answer, and are left alone;
/// indexers are left alone too.
pub(crate) struct ThrowInGetter(RuleInfo);

impl ThrowInGetter {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-getter",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a property getter throws an exception other than the few that a getter is expected to throw",
        ))
    }
}

impl Default for ThrowInGetter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowInGetter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["throw"]) {
            return;
        }
        for kind in [THROW_STMT, THROW_EXPR] {
            for throw in cx.nodes_of(kind) {
                let Some(body) = enclosing_body(throw) else { continue };
                let getter = (body.kind() == ACCESSOR
                    && body.first_token().is_some_and(|t| t.text() == b"get")
                    || body.kind() == ACCESSOR && accessor_keyword(body) == Some(&b"get"[..]))
                    && body
                        .parent()
                        .and_then(tx0_syntax::SyntaxNode::parent)
                        .is_some_and(|p| p.kind() == PROPERTY_DECL)
                    || (body.kind() == PROPERTY_DECL && throw.ancestors().any(|a| a.kind() == ARROW_BODY));
                if !getter {
                    continue;
                }
                let Some(ty) = thrown_type(throw) else { continue };
                if ALLOWED.iter().any(|a| ty.ends_with(a)) {
                    continue;
                }
                let Some(keyword) = throw.first_token() else { continue };
                report_token(cx, keyword, throw, format!("a property getter throws `{ty}`")).emit();
            }
        }
    }
}

const ALLOWED: [&str; 5] = [
    "InvalidOperationException",
    "UnreachableException",
    "ObjectDisposedException",
    "NotSupportedException",
    "NotImplementedException",
];

/// The keyword of an accessor, after its modifiers.
fn accessor_keyword(accessor: SyntaxNode<'_>) -> Option<&[u8]> {
    accessor
        .child_tokens()
        .map(tx0_syntax::SyntaxToken::text)
        .find(|t| matches!(*t, b"get" | b"set" | b"init" | b"add" | b"remove"))
}

/// The type of `throw new T(...)`.
fn thrown_type(throw: SyntaxNode<'_>) -> Option<String> {
    let created = throw.first_child().filter(|c| c.kind() == tx0_csharp::kind::OBJECT_CREATION)?;
    type_child(created).map(type_text)
}
