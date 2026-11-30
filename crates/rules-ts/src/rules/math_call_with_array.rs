use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARRAY_TYPE, CALL_EXPR, NAME, NAME_REF, READONLY_KW, TYPE_ANNOTATION, TYPE_OPERATOR, TYPE_REF,
};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{arguments, callee, unparen};

/// `Math.max` and `Math.min` take numbers as separate arguments. An array passed whole is
/// converted to a number, which gives `NaN` for any array with more than one element.
/// Spreading it, `Math.max(...values)`, passes the elements.
///
/// Reported are calls of `Math.max` and `Math.min` with a single argument that is an array
/// literal, or a local variable or parameter initialized with one or declared with an array
/// type such as `number[]`, `readonly number[]` or `Array<number>`.
pub(crate) struct MathCallWithArray(RuleInfo);

impl MathCallWithArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "math-call-with-array",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Math.max` or `Math.min` is given an array, which it converts to `NaN`",
        ))
    }
}

impl Default for MathCallWithArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MathCallWithArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("Math.m") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !callee(call).is_some_and(|c| matches!(c.text(), b"Math.max" | b"Math.min")) {
                continue;
            }
            let args = arguments(call);
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            let array = arg.kind() == ARRAY_EXPR && arg.children().count() > 1
                || arg.kind() == NAME_REF && {
                    let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                    match scopes.resolve(arg) {
                        Target::Variable(var) => scopes.bindings(var).any(|b| {
                            b.node.first_child().is_some_and(|n| n.kind() == NAME)
                                && (b
                                    .node
                                    .children()
                                    .last()
                                    .map(unparen)
                                    .is_some_and(|v| v.kind() == ARRAY_EXPR)
                                    || b.node
                                        .child(TYPE_ANNOTATION)
                                        .and_then(SyntaxNode::first_child)
                                        .is_some_and(array_type))
                        }),
                        _ => false,
                    }
                };
            if array {
                cx.report(
                    call,
                    "this passes an array where separate numbers are expected, which gives `NaN`",
                )
                .emit();
            }
        }
    }
}

/// Whether a type is an array type: `T[]`, `readonly T[]`, `Array<T>` or `ReadonlyArray<T>`.
fn array_type(ty: SyntaxNode<'_>) -> bool {
    match ty.kind() {
        k if k == ARRAY_TYPE => true,
        k if k == TYPE_OPERATOR => {
            ty.child_token(READONLY_KW).is_some() && ty.first_child().is_some_and(|t| t.kind() == ARRAY_TYPE)
        }
        k if k == TYPE_REF => {
            let mut tokens = ty.child_tokens();
            matches!(tokens.next().map(tx0_syntax::SyntaxToken::text), Some(b"Array" | b"ReadonlyArray"))
                && tokens.next().is_none()
        }
        _ => false,
    }
}
