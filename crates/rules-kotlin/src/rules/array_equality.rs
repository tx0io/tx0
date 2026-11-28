use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// For arrays, `==` and `equals` are true only for the same array object; two arrays with the
/// same elements are not equal. `contentEquals` compares the elements. Reported when an operand
/// is known to be an array from its declaration.
pub(crate) struct ArrayEquality(RuleInfo);

impl ArrayEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "arrays are compared with `==`, which compares their identity, not their elements",
        ))
    }
}

impl Default for ArrayEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let is_array = |node: SyntaxNode<'_>| {
            let node = unparen(node);
            node.kind() == NAME_REF
                && scopes
                    .var_of(node)
                    .and_then(|v| known_type(&scopes, v))
                    .is_some_and(|k| k.name == "Array" || ARRAYS.contains(&k.name.as_str()))
        };
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            if !matches!(op.kind(), EQ2 | NEQ) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            if is_literal(right, &[NULL_KW]) || is_literal(left, &[NULL_KW]) {
                continue;
            }
            if is_array(left) || is_array(right) {
                cx.report(node, format!("`{}` compares the identity of arrays", token_text(op)))
                    .note("use `contentEquals` to compare the elements")
                    .emit();
            }
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("equals") || call.arg_count() != 1 {
                continue;
            }
            if call.receiver().is_some_and(is_array) {
                cx.report(node, "`equals` compares the identity of arrays")
                    .note("use `contentEquals` to compare the elements")
                    .emit();
            }
        }
    }
}

const ARRAYS: &[&str] = &[
    "IntArray",
    "LongArray",
    "ByteArray",
    "CharArray",
    "ShortArray",
    "FloatArray",
    "DoubleArray",
    "BooleanArray",
];
