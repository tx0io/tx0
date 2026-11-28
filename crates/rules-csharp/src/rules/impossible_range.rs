use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{int_value, one_line, operation, plain_path, same_tokens, unparen};

use super::info;

/// `x > 10 && x < 5` is false for every `x`, and `x < 5 || x > 3` true for every `x`: the
/// ranges of the two comparisons do not overlap, or cover everything. Such a condition
/// usually has a bound or an operator swapped. The rule looks at `&&` and `||` whose operands
/// both compare the same simple name or member with an integer literal, with `<`, `<=`, `>`,
/// `>=`, `==` or `!=`; it treats the values as real numbers, so it never relies on the
/// variable being an integer.
pub(crate) struct ImpossibleRange(RuleInfo);

impl ImpossibleRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-range",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "two comparisons of the same value with constants are joined so that the result is always false or always true",
        ))
    }
}

impl Default for ImpossibleRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["&&", "||"]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let and = match op.operator {
                "&&" => true,
                "||" => false,
                _ => continue,
            };
            let (Some(a), Some(b)) = (bound(op.left), bound(op.right)) else { continue };
            if !same_tokens(a.0, b.0) {
                continue;
            }
            // `a || b` is always true when `!a && !b` is always false.
            let (a, b) =
                if and { ((a.1, a.2), (b.1, b.2)) } else { ((negate(a.1), a.2), (negate(b.1), b.2)) };
            if !empty(a, b) {
                continue;
            }
            let shown = one_line(cx, expr);
            let answer = if and { "false" } else { "true" };
            cx.report(expr, format!("`{shown}` is always {answer}"))
                .note("check the bounds and the operators")
                .emit();
        }
    }
}

/// A comparison `subject op constant`, with the constant moved to the right.
fn bound(expr: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &'static str, i128)> {
    let op = operation(unparen(expr))?;
    let flip = |o: &str| -> Option<&'static str> {
        Some(match o {
            "<" => ">",
            "<=" => ">=",
            ">" => "<",
            ">=" => "<=",
            "==" => "==",
            "!=" => "!=",
            _ => return None,
        })
    };
    let same = |o: &str| flip(o).and_then(flip);
    if let (Some(c), true) = (int_value(op.right), plain_path(op.left)) {
        return Some((op.left, same(op.operator)?, c));
    }
    if let (Some(c), true) = (int_value(op.left), plain_path(op.right)) {
        return Some((op.right, flip(op.operator)?, c));
    }
    None
}

fn negate(op: &'static str) -> &'static str {
    match op {
        "<" => ">=",
        "<=" => ">",
        ">" => "<=",
        ">=" => "<",
        "==" => "!=",
        _ => "==",
    }
}

/// One end of an interval: the bound and whether it is included.
type End = Option<(i128, bool)>;

/// A comparison as an interval with open or closed ends; `!=` has no interval.
fn interval((op, bound): (&str, i128)) -> Option<(End, End)> {
    Some(match op {
        "<" => (None, Some((bound, false))),
        "<=" => (None, Some((bound, true))),
        ">" => (Some((bound, false)), None),
        ">=" => (Some((bound, true)), None),
        "==" => (Some((bound, true)), Some((bound, true))),
        _ => return None,
    })
}

/// Whether no real number satisfies both comparisons.
fn empty(first: (&str, i128), second: (&str, i128)) -> bool {
    let (Some(one), Some(two)) = (interval(first), interval(second)) else { return false };
    let low = match (one.0, two.0) {
        (Some(p), Some(q)) => Some(if p.0 > q.0 || (p.0 == q.0 && !p.1) { p } else { q }),
        (p, q) => p.or(q),
    };
    let high = match (one.1, two.1) {
        (Some(p), Some(q)) => Some(if p.0 < q.0 || (p.0 == q.0 && !p.1) { p } else { q }),
        (p, q) => p.or(q),
    };
    match (low, high) {
        (Some(lower), Some(upper)) => lower.0 > upper.0 || (lower.0 == upper.0 && !(lower.1 && upper.1)),
        _ => false,
    }
}
