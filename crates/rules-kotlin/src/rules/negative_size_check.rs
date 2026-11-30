use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// The size of a collection, an array or a string is never negative, so `list.size < 0` is
/// always false and `text.length >= 0` always true. Such a test was usually meant to be
/// `== 0`, `> 0` or `isEmpty()`, and the code it guards never runs or always runs.
///
/// Reported for `size`, `length` and `count()` compared with `0` when the receiver is
/// known to be a collection, an array, a map or a string: from its declaration, a factory
/// such as `listOf`, a string literal, or a chain of collection operations. A property of
/// the same name in another class, which may well be negative, is left alone.
pub(crate) struct NegativeSizeCheck(RuleInfo);

impl NegativeSizeCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-size-check",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a size or length is compared with 0 in a way that is always true or always false",
        ))
    }
}

impl Default for NegativeSizeCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegativeSizeCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("0") {
            return;
        }
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            let Some((left, right)) = operands(node) else { continue };
            // `size < 0` is false, `size >= 0` true; `0 > size` false, `0 <= size` true.
            let verdict = match op.kind() {
                LT if is_zero(right) && is_size(&scopes, left) => "false",
                GT_EQ if is_zero(right) && is_size(&scopes, left) => "true",
                GT if is_zero(left) && is_size(&scopes, right) => "false",
                LT_EQ if is_zero(left) && is_size(&scopes, right) => "true",
                _ => continue,
            };
            cx.report(
                node,
                format!("`{}` is always {verdict}, as a size is never negative", cx.one_line(node)),
            )
            .note("compare with `== 0` or `> 0`, or use `isEmpty()` or `isNotEmpty()`")
            .emit();
        }
    }
}

fn is_zero(node: SyntaxNode<'_>) -> bool {
    int_value(node) == Some(0)
}

/// Types whose size or length is never negative.
const SIZED: &[&str] = &[
    "List",
    "MutableList",
    "ArrayList",
    "LinkedList",
    "Set",
    "MutableSet",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "Map",
    "MutableMap",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "Collection",
    "MutableCollection",
    "Array",
    "IntArray",
    "LongArray",
    "ByteArray",
    "CharArray",
    "ShortArray",
    "FloatArray",
    "DoubleArray",
    "BooleanArray",
    "String",
    "CharSequence",
    "StringBuilder",
    "ArrayDeque",
    "Sequence",
];

/// Collection operations that give a collection or a string.
const COLLECTION_RESULTS: &[&str] = &[
    "filter",
    "filterNot",
    "filterNotNull",
    "map",
    "mapNotNull",
    "toList",
    "toMutableList",
    "toSet",
    "keys",
    "values",
    "entries",
    "split",
    "trim",
    "substring",
    "lines",
    "distinct",
    "sorted",
    "toByteArray",
    "toCharArray",
    "toTypedArray",
    "listOf",
    "setOf",
    "mapOf",
    "arrayOf",
    "mutableListOf",
    "emptyList",
];

/// Whether an expression is `x.size`, `x.length`, `x.count()` or `x.length()` on a receiver
/// that is known to be sized.
fn is_size(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let (receiver, member) = match expr.kind() {
        DOT_EXPR => (expr.first_child(), expr.last_token().map(token_text)),
        CALL_EXPR => match Call::of(expr) {
            Some(c) if c.arg_count() == 0 && c.lambdas().is_empty() && c.callee.kind() == DOT_EXPR => {
                (c.receiver(), c.name())
            }
            _ => return false,
        },
        _ => return false,
    };
    let (Some(receiver), Some(member)) = (receiver, member) else { return false };
    let wanted = if expr.kind() == DOT_EXPR { ["size", "length"] } else { ["count", "length"] };
    wanted.contains(&member) && sized(scopes, receiver)
}

fn sized(scopes: &Scopes<'_>, receiver: SyntaxNode<'_>) -> bool {
    let receiver = unparen(receiver);
    if let Some(known) = expr_type(scopes, receiver) {
        return SIZED.contains(&known.name.as_str());
    }
    if receiver.kind() == NAME_REF
        && let Some(var) = scopes.var_of(receiver)
        && let Some(known) = known_type(scopes, var)
    {
        return SIZED.contains(&known.name.as_str());
    }
    match receiver.kind() {
        CALL_EXPR => Call::of(receiver).and_then(Call::name).is_some_and(|n| COLLECTION_RESULTS.contains(&n)),
        DOT_EXPR => {
            receiver.last_token().is_some_and(|t| matches!(token_text(t), "keys" | "values" | "entries"))
        }
        _ => false,
    }
}
