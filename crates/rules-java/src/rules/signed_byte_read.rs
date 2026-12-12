use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ARRAY_ACCESS, ARRAY_TYPE, BYTE_KW, CLASS_BODY, CLASS_DECL, ENUM_BODY, EXTENDS_CLAUSE, LAMBDA_EXPR,
    METHOD_DECL, PRIMITIVE_TYPE, RETURN_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_syntax::shape::nearest;

use super::info;
use crate::decl::{is_method, owner_type, simple_name};
use crate::scope::Scopes;
use crate::syntax::{is_body, unparen};
use crate::types::{Type, type_of};

/// `InputStream.read()` returns a byte as a number from 0 to 255, and -1 at the end of the
/// stream. An override that returns a `byte` directly, as `return buffer[position++];`,
/// returns -1 to -128 for bytes above 127: callers take the first such byte for the end of
/// the stream. `buffer[position++] & 0xFF` gives the value the contract asks for.
///
/// Reported in `read()` methods of classes that extend `InputStream` or `FilterInputStream`,
/// for returned values of type `byte`.
pub(crate) struct SignedByteRead(RuleInfo);

impl SignedByteRead {
    pub(crate) fn new() -> Self {
        Self(info(
            "signed-byte-read",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`read()` of an input stream returns a signed byte, so bytes above 127 look like the end",
        ))
    }
}

impl Default for SignedByteRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SignedByteRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen) else { continue };
            // The member the return is in, below the first class body or lambda: a method has
            // no other method between it and its own body, so it is the nearest of either.
            let Some(method) = nearest(ret, &[LAMBDA_EXPR, CLASS_BODY, ENUM_BODY, METHOD_DECL])
                .filter(|m| m.kind() == METHOD_DECL && m.parent().is_some_and(is_body))
                .filter(|m| is_method(*m, "read", 0))
            else {
                continue;
            };
            let stream = owner_type(method)
                .filter(|c| c.kind() == CLASS_DECL)
                .and_then(|c| c.child(EXTENDS_CLAUSE))
                .is_some_and(|e| {
                    e.children()
                        .any(|t| matches!(simple_name(t), Some(b"InputStream" | b"FilterInputStream")))
                });
            if !stream || !is_byte(&scopes, value) {
                continue;
            }
            cx.report(value, "this returns a signed byte, so values above 127 come out negative")
                .note("mask it with `& 0xFF`; -1 means the end of the stream")
                .emit();
        }
    }
}

/// Whether an expression is a `byte`: a variable of that type, or an element of a `byte[]`.
fn is_byte(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    if type_of(scopes, expr) == Some(Type::Byte) {
        return true;
    }
    if expr.kind() != ARRAY_ACCESS {
        return false;
    }
    let Some(array) = expr.first_child() else { return false };
    let Some(var) = scopes.variable_of(array) else { return false };
    var.ty.is_some_and(|t| {
        let element = if t.kind() == ARRAY_TYPE { t.first_child() } else { var.array.then_some(t) };
        element.is_some_and(|e| e.kind() == PRIMITIVE_TYPE && e.child_token(BYTE_KW).is_some())
    })
}
