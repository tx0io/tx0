use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, BINARY_EXPR, INTERFACE_DECL, LITERAL, NAME, TEMPLATE_EXPR, TYPE_ALIAS_DECL,
};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{constant, one_line, operation, recovered, unparen};

/// `"a" in "abc"`, `key in ["a", "b"]`, `x instanceof "Date"`, `x instanceof Props`: the
/// right side of `in` and `instanceof` does not fit the operator.
///
/// - `in` with a string, number or other primitive literal on the right throws a
///   `TypeError`; with an array literal, it tests the indexes `"0"`, `"1"`, ..., not the
///   values, so `"a" in ["a"]` is false. `includes` tests the values.
/// - `instanceof` with a literal, an arrow function or another value that is not a
///   constructor on the right throws a `TypeError`; so does one whose right side is a
///   TypeScript interface or type alias, which do not exist at run time, unless the name
///   is also a global constructor, as `File` or `DragEvent`.
pub(crate) struct MembershipTestMisuse(RuleInfo);

impl MembershipTestMisuse {
    pub(crate) fn new() -> Self {
        Self(info(
            "membership-test-misuse",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the right side of `in` or `instanceof` is a value the operator cannot test against",
        ))
    }
}

impl Default for MembershipTestMisuse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MembershipTestMisuse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "in" || o.operator == "instanceof")
            else {
                continue;
            };
            let right = unparen(op.right);
            let message = if op.operator == "in" {
                if primitive(right) {
                    format!("`in` cannot look into `{}`, a primitive, and throws", one_line(cx, right))
                } else if right.kind() == ARRAY_EXPR {
                    "`in` tests the indexes of an array, not its values; use `includes`".to_owned()
                } else {
                    continue;
                }
            } else if primitive(right) || right.kind() == ARROW_FUNCTION || right.kind() == ARRAY_EXPR {
                format!("`{}` is not a constructor, so `instanceof` throws", one_line(cx, right))
            } else if right.kind() == tx0_ts::kind::NAME_REF {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if scopes.resolve(right) != Target::Unknown
                    || !declares_type(cx, right.text())
                    || global_constructor(right.text())
                {
                    continue;
                }
                format!(
                    "`{}` is only a type and does not exist at run time, so `instanceof` throws",
                    one_line(cx, right)
                )
            } else {
                continue;
            };
            if recovered(expr) {
                continue;
            }
            cx.report(expr, message).emit();
        }
    }
}

fn primitive(expr: SyntaxNode<'_>) -> bool {
    (expr.kind() == LITERAL && constant(expr).is_some()) || expr.kind() == TEMPLATE_EXPR
}

/// Whether a name is a constructor that JavaScript engines, browsers or Node.js provide. A
/// file may declare an interface of the same name, to add members to it or to describe
/// it, and the global still exists at run time: `declare global { interface DragEvent
/// {...} }` with `event instanceof DragEvent`.
fn global_constructor(name: &[u8]) -> bool {
    const GLOBALS: [&[u8]; 40] = [
        b"Array",
        b"ArrayBuffer",
        b"Blob",
        b"BroadcastChannel",
        b"Buffer",
        b"DataView",
        b"Date",
        b"Document",
        b"DocumentFragment",
        b"DOMException",
        b"File",
        b"FileList",
        b"FormData",
        b"Function",
        b"Headers",
        b"Image",
        b"Map",
        b"MessagePort",
        b"Node",
        b"NodeList",
        b"Number",
        b"Object",
        b"Promise",
        b"Range",
        b"ReadableStream",
        b"RegExp",
        b"Request",
        b"Response",
        b"Selection",
        b"Set",
        b"ShadowRoot",
        b"String",
        b"Symbol",
        b"Text",
        b"URL",
        b"URLSearchParams",
        b"WeakMap",
        b"WeakSet",
        b"Window",
        b"Worker",
    ];
    GLOBALS.contains(&name)
        || [&b"Event"[..], b"Element", b"Error", b"Array"].iter().any(|suffix| name.ends_with(suffix))
}

/// Whether the file declares an interface or type alias of the given name.
fn declares_type(cx: &Context<'_>, name: &[u8]) -> bool {
    cx.nodes_of(INTERFACE_DECL)
        .chain(cx.nodes_of(TYPE_ALIAS_DECL))
        .any(|d| d.child(NAME).is_some_and(|n| n.text() == name))
}
