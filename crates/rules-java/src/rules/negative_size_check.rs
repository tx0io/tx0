use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BINARY_EXPR, CLASS_TYPE, FIELD_ACCESS, IDENT, INT_LITERAL, LITERAL, METHOD_CALL, NAME_TOKENS,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, asserted, one_line, operation, recovered, unparen};
use crate::types::{STRING, Type, type_of};

/// `list.size() < 0`, `array.length >= 0`: a size or length is never negative, so the
/// first comparison is always false and the second always true. Usually `<= 0`, `> 0` or
/// `== 0` was meant.
///
/// The size must be `.length` of an array, `length()` of a `String` or `StringBuilder`, or
/// `size()` of a variable declared as one of the collections and maps of `java.util`, with
/// types that follow from this file.
pub(crate) struct NegativeSizeCheck(RuleInfo);

impl NegativeSizeCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-size-check",
            Tier::Default,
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

/// The collections and maps of `java.util` whose `size()` counts elements.
const COLLECTIONS: [&str; 21] = [
    "java.util.ArrayDeque",
    "java.util.ArrayList",
    "java.util.Collection",
    "java.util.Deque",
    "java.util.HashMap",
    "java.util.HashSet",
    "java.util.LinkedHashMap",
    "java.util.LinkedHashSet",
    "java.util.LinkedList",
    "java.util.List",
    "java.util.Map",
    "java.util.NavigableMap",
    "java.util.NavigableSet",
    "java.util.PriorityQueue",
    "java.util.Queue",
    "java.util.Set",
    "java.util.SortedMap",
    "java.util.SortedSet",
    "java.util.TreeMap",
    "java.util.TreeSet",
    "java.util.Vector",
];

impl Rule for NegativeSizeCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (size, always) = match op.operator {
                "<" if zero(op.right) => (op.left, false),
                ">=" if zero(op.right) => (op.left, true),
                ">" if zero(op.left) => (op.right, false),
                "<=" if zero(op.left) => (op.right, true),
                _ => continue,
            };
            let size = unparen(size);
            if size.kind() != METHOD_CALL && size.kind() != FIELD_ACCESS {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !is_size(scopes, size) || asserted(expr) || recovered(expr) {
                continue;
            }
            let (text, size_text) = (one_line(cx, expr), one_line(cx, size));
            cx.report(expr, format!("`{text}` is always {always}: `{size_text}` is never negative")).emit();
        }
    }
}

/// Whether an expression is the integer literal 0.
fn zero(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == INT_LITERAL && t.text() == b"0")
}

/// Whether an expression is the length of an array or string or the size of a collection.
fn is_size(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    if expr.kind() == FIELD_ACCESS {
        let named_length =
            expr.last_token().is_some_and(|t| NAME_TOKENS.contains(t.kind()) && t.text() == b"length");
        let owner = expr.first_child();
        return named_length && owner.is_some_and(|o| type_of(scopes, o) == Some(Type::Array));
    }
    let Some(call) = Call::of(expr) else { return false };
    let Some(receiver) = call.receiver.filter(|_| call.arg_count() == 0) else { return false };
    if call.named("length") {
        let ty = type_of(scopes, receiver);
        return ty == Some(STRING) || ty == Some(Type::Class("java.lang.StringBuilder"));
    }
    if !call.named("size") {
        return false;
    }
    let declared = scopes.variable_of(receiver).filter(|v| !v.array).and_then(|v| v.ty);
    let Some(ty) = declared.filter(|t| t.kind() == CLASS_TYPE) else { return false };
    let mut names = ty.child_tokens().filter(|t| t.kind() == IDENT);
    let (Some(name), None) = (names.next(), names.next()) else { return false };
    COLLECTIONS.iter().any(|q| scopes.type_is(name.text(), q))
}
