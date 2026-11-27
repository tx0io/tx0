use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_BODY, CLASS_DECL, CLASS_TYPE, EXTENDS_CLAUSE, METHOD_CALL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::enclosing_code;
use super::support::news_of;
use crate::syntax::Call;

/// `new ObjectInputStream(input).readObject()` builds whatever objects the bytes describe,
/// running code of any class on the class path while it does. Bytes that come from outside
/// can use this to run commands. `XMLDecoder` does the same from XML.
///
/// An `ObjectInputStream` is left alone when the code that makes it sets an
/// `ObjectInputFilter`, when it is an anonymous subclass, which may check classes in
/// `resolveClass`, and inside classes that extend `ObjectInputStream` themselves.
pub(crate) struct UnfilteredDeserialization(RuleInfo);

impl UnfilteredDeserialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "unfiltered-deserialization",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-502"],
            "objects are deserialized from a stream without a filter on their classes",
        ))
    }
}

impl Default for UnfilteredDeserialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnfilteredDeserialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in news_of(cx, &["ObjectInputStream", "XMLDecoder"]) {
            let Some(class) = expr.child(CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token) else {
                continue;
            };
            match class.text() {
                b"ObjectInputStream" if expr.child(CLASS_BODY).is_none() && !filtered(expr) => {
                    found.push((expr, "ObjectInputStream"));
                }
                b"XMLDecoder" => found.push((expr, "XMLDecoder")),
                _ => {}
            }
        }
        for (expr, class) in found {
            cx.report(expr, format!("this `{class}` builds objects of any class the input names"))
                .note(
                    "an `ObjectInputFilter` that allows only the expected classes keeps foreign classes out",
                )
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
