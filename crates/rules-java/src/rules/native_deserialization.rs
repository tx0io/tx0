use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, CLASS_TYPE, EXTENDS_CLAUSE, METHOD_CALL, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::enclosing_code;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::syntax::Call;

/// `new ObjectInputStream(input).readObject()` recreates whatever object graph the bytes
/// describe, running code of the classes involved while it does. Bytes from outside the
/// program can name classes on the class path whose deserialization does harm, a well-known
/// route to remote code execution (CWE-502). A data format such as JSON with explicit
/// types, or an `ObjectInputFilter`, keeps that under control.
///
/// Reported is every `ObjectInputStream` and `XMLDecoder` created; whether its input is
/// trusted cannot be seen from the code, so the rule is in the strict tier. A stream is left
/// alone when the code that makes it sets an `ObjectInputFilter`, when it is an anonymous
/// subclass, which may check classes in `resolveClass`, and inside classes that extend
/// `ObjectInputStream` themselves.
pub(crate) struct NativeDeserialization(RuleInfo);

impl NativeDeserialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "native-deserialization",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-502"],
            "objects are read back with Java's built-in serialization",
        ))
    }
}

impl Default for NativeDeserialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NativeDeserialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(class) = new.child(CLASS_TYPE) else { continue };
            let decoder = names_type(&scopes, class, "java.beans.XMLDecoder");
            let stream = names_type(&scopes, class, "java.io.ObjectInputStream")
                && new.child(tx0_java::kind::CLASS_BODY).is_none()
                && !filtered(new);
            if !stream && !decoder {
                continue;
            }
            let what = if decoder { "decoder" } else { "stream" };
            cx.report(new, format!("this {what} recreates any object graph its input describes"))
                .note("read untrusted input with a data format, or set an `ObjectInputFilter`")
                .emit();
        }
    }
}

/// Whether the code around a stream sets a filter, or the stream is made inside a subclass.
fn filtered(expr: SyntaxNode<'_>) -> bool {
    let subclass = expr.ancestors().filter(|a| a.kind() == CLASS_DECL).any(|c| {
        c.child(EXTENDS_CLAUSE).is_some_and(|e| {
            e.descendants().any(|d| {
                d.kind() == CLASS_TYPE && d.last_token().is_some_and(|t| t.text() == b"ObjectInputStream")
            })
        })
    });
    subclass
        || enclosing_code(expr).is_some_and(|code| {
            code.descendants()
                .filter(|d| d.kind() == METHOD_CALL)
                .filter_map(Call::of)
                .any(|c| c.named("setObjectInputFilter") || c.named("setSerialFilter"))
        })
}
