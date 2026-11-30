use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BINARY_EXPR, COMPOUND_STMT, GT_EQ, LAMBDA_EXPR, LT_EQ, NAME_REF, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::cxx::{params, std_calls};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `std::sort(v.begin(), v.end(), [](int a, int b) { return a <= b; })`: the algorithms
/// of the standard library that order elements need a comparison that is a strict weak
/// ordering, false for two equal elements. `<=` and `>=` are true for them, and with such
/// a comparison `std::sort` may read past the end of the range or loop; the behaviour is
/// undefined. `<` or `>` orders the same elements correctly.
///
/// The rule looks at lambdas passed to the sorting, heap, merge and minimum or maximum
/// algorithms of `std`, whose body is one `return` of `<=` or `>=` between the same
/// expression of the first parameter and of the second, as `a.rank <= b.rank`. The binary
/// searches are left alone: they only need the range to be split by the comparison, and
/// `<=` against the value searched for is a valid way to find the other end.
pub(crate) struct ComparatorNotStrict(RuleInfo);

impl ComparatorNotStrict {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparator-not-strict",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a comparison given to a sorting algorithm uses `<=` or `>=`, which is no strict ordering",
        ))
    }
}

impl Default for ComparatorNotStrict {
    fn default() -> Self {
        Self::new()
    }
}

/// The algorithms whose comparison must be a strict weak ordering.
const ORDERING: &[&str] = &[
    "sort",
    "stable_sort",
    "partial_sort",
    "partial_sort_copy",
    "nth_element",
    "make_heap",
    "push_heap",
    "pop_heap",
    "sort_heap",
    "merge",
    "inplace_merge",
    "min_element",
    "max_element",
    "minmax_element",
    "is_sorted",
    "is_sorted_until",
];

impl Rule for ComparatorNotStrict {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("=") {
            return;
        }
        let scopes = Scopes::of(cx);
        for (call, name) in std_calls(cx, ORDERING) {
            let Some(arguments) = call.arguments() else { continue };
            let Some(lambda) = arguments.last().map(|a| unparen(*a)).filter(|a| a.kind() == LAMBDA_EXPR)
            else {
                continue;
            };
            let Some(compare) = non_strict(lambda) else { continue };
            if !as_written(&scopes, compare) {
                continue;
            }
            let operator = operation(compare).map(|o| o.operator_text()).unwrap_or_default();
            let strict = if operator == "<=" { "<" } else { ">" };
            cx.report(
                compare,
                format!("`std::{name}` needs a strict ordering, but `{operator}` is true for equal elements"),
            )
            .note(format!("use `{strict}`; with `{operator}` the algorithm's behaviour is undefined"))
            .emit();
        }
    }
}

/// The `<=` or `>=` that the lambda's one `return` compares its two parameters with.
fn non_strict(lambda: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let all = params(lambda);
    let [first, second] = all.as_slice() else { return None };
    let (first, second) = (param_name(*first)?, param_name(*second)?);
    let body = lambda.child(COMPOUND_STMT)?;
    let statements: Vec<_> = body.children().collect();
    let [only] = statements.as_slice() else { return None };
    if only.kind() != RETURN_STMT {
        return None;
    }
    let value = unparen(only.first_child()?);
    if value.kind() != BINARY_EXPR {
        return None;
    }
    let op = operation(value)?;
    if op.op() != LT_EQ && op.op() != GT_EQ {
        return None;
    }
    let (a, b) = (only_name(op.left)?, only_name(op.right)?);
    if !((a == first && b == second) || (a == second && b == first)) {
        return None;
    }
    // Both sides must read the same part of each element: `x.end <= y.begin` orders
    // intervals that do not overlap strictly.
    let shape = |side: SyntaxNode<'_>, name: &[u8]| -> Vec<Vec<u8>> {
        side.tokens().map(|t| if t.text() == name { b"\0".to_vec() } else { t.text().to_vec() }).collect()
    };
    (shape(op.left, a) == shape(op.right, b)).then_some(value)
}

/// The one name that an expression reads, if it reads exactly one: `a` in `a.size()` or
/// `a.first`.
fn only_name(expr: SyntaxNode<'_>) -> Option<&[u8]> {
    let mut found: Option<&[u8]> = None;
    for name in std::iter::once(expr).chain(expr.descendants()).filter(|n| n.kind() == NAME_REF) {
        let text = name.first_token()?.text();
        if found.is_some_and(|f| f != text) {
            return None;
        }
        found = Some(text);
    }
    found
}

/// The declared name of a parameter.
fn param_name(param: SyntaxNode<'_>) -> Option<&[u8]> {
    let declarator = param
        .children()
        .filter(|c| c.kind() != tx0_cpp::kind::SPECIFIERS && c.kind() != tx0_cpp::kind::ATTRIBUTE_SPEC)
        .last()?;
    let name = std::iter::once(declarator)
        .chain(declarator.descendants())
        .find(|n| n.kind() == tx0_cpp::kind::NAME)?;
    Some(name.first_token()?.text())
}
