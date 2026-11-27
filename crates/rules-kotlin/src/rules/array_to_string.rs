use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `"ids: $ids"` or `ids.toString()` for an array gives something like `[I@1b6d3586`.
/// `contentToString()` or `joinToString()` give the elements. Reported for variables known to
/// be arrays from their declared type or their initializer.
pub(crate) struct ArrayToString(RuleInfo);

impl ArrayToString {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-to-string",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an array is turned into a string, which shows its type and address, not its elements",
        ))
    }
}

impl Default for ArrayToString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayToString {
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
        for node in cx.nodes_of(SHORT_TEMPLATE) {
            let Some(name) = node.first_child() else { continue };
            if is_array(name) {
                cx.report(
                    node,
                    format!("`{}` is an array, which prints as its type and address", text(name)),
                )
                .note("use `contentToString()` or `joinToString()`")
                .emit();
            }
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("toString") || call.arg_count() != 0 {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            if is_array(receiver) {
                cx.report(
                    node,
                    format!(
                        "`{}` is an array, which prints as its type and address",
                        text(unparen(receiver))
                    ),
                )
                .note("use `contentToString()` or `joinToString()`")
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
