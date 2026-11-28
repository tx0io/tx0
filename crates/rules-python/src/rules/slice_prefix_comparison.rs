use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BANG_EQ, COLON, COMPARE_EXPR, EQ_EQ, LITERAL, MINUS, SLICE, STRING_LIT, SUBSCRIPT_EXPR, UNARY_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use crate::syntax::{string_value, unparen};

use super::info;

/// `name[:4] == "test"` and `path[-3:] == ".py"` test a prefix or suffix by building a new
/// string and counting characters by hand; the count goes stale when the literal changes.
/// `name.startswith("test")` and `path.endswith(".py")` say the same.
pub(crate) struct SlicePrefixComparison(RuleInfo);

impl SlicePrefixComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "slice-prefix-comparison",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a slice from the start or end of a string is compared with a literal of the same length, which `startswith` or `endswith` says directly",
        ))
    }
}

impl Default for SlicePrefixComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SlicePrefixComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(':') {
            return;
        }
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let ops = compare.child_tokens().filter(|t| t.kind() == EQ_EQ || t.kind() == BANG_EQ).count();
            let parts: Vec<_> = compare.children().map(unparen).collect();
            let [a, b] = parts.as_slice() else { continue };
            if ops != 1 {
                continue;
            }
            let (subscript, literal) = if a.kind() == SUBSCRIPT_EXPR { (*a, *b) } else { (*b, *a) };
            if subscript.kind() != SUBSCRIPT_EXPR || literal.kind() != STRING_LIT {
                continue;
            }
            let Some(length) =
                string_value(literal).map(|v| String::from_utf8_lossy(&v.value).chars().count())
            else {
                continue;
            };
            let Some(slice) = subscript.children().nth(1).filter(|s| s.kind() == SLICE) else { continue };
            if let Some(method) = prefix_or_suffix(slice, length) {
                cx.report(compare, format!("`{method}` tests this without counting characters")).emit();
            }
        }
    }
}

/// `startswith` for `[:n]` and `endswith` for `[-n:]`, when `n` is the literal's length.
fn prefix_or_suffix(slice: SyntaxNode<'_>, length: usize) -> Option<&'static str> {
    let elements: Vec<Element<'_>> = slice.elements().collect();
    let colons = elements.iter().filter(|e| matches!(e, Element::Token(t) if t.kind() == COLON)).count();
    if colons != 1 {
        return None;
    }
    let before = elements
        .iter()
        .take_while(|e| !matches!(e, Element::Token(t) if t.kind() == COLON))
        .find_map(|e| e.into_node());
    let after = elements
        .iter()
        .skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == COLON))
        .find_map(|e| e.into_node());
    let number = |n: SyntaxNode<'_>| {
        (n.kind() == LITERAL).then(|| std::str::from_utf8(n.text()).ok()?.parse::<usize>().ok()).flatten()
    };
    match (before, after) {
        (None, Some(end)) if number(end) == Some(length) && length > 0 => Some("startswith"),
        (Some(start), None)
            if start.kind() == UNARY_EXPR
                && start.first_token().is_some_and(|t| t.kind() == MINUS)
                && start.first_child().and_then(number) == Some(length) =>
        {
            Some("endswith")
        }
        _ => None,
    }
}
