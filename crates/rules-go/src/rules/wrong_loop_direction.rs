use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BINARY_EXPR, BLOCK, CALL_EXPR, FOR_CLAUSE, GT, GT_EQ, INT, LITERAL, LT, LT_EQ, MINUS, NAME, PLUS,
    SHORT_VAR_DECL, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{for_clause, may_change, one_line, operator, same_tokens, step, unparen};

/// `for i := n; i >= 0; i++`: a loop whose post statement moves the counter away from the
/// bound of its condition runs until the counter overflows, or not at all. Usually the
/// comparison or the step was copied from a loop that went the other way.
///
/// The condition must compare the counter itself with a bound that does not mention it,
/// the step must be `++`, `--` or a positive literal, and the body must not change the
/// counter. The init statement must declare the counter as an `int`: with an unsigned
/// counter, running until it wraps around, as in `for i := uint(1); i > 0; i++`, can be
/// meant, and so can counting down past zero in `for i := n - 1; i < n; i--`.
pub(crate) struct WrongLoopDirection(RuleInfo);

impl WrongLoopDirection {
    pub(crate) fn new() -> Self {
        Self(info(
            "wrong-loop-direction",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a loop steps its counter away from the bound of its condition",
        ))
    }
}

impl Default for WrongLoopDirection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WrongLoopDirection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(FOR_CLAUSE) {
            let [Some(init), Some(condition), Some(post)] = for_clause(clause) else { continue };
            let Some((counter, up)) = step(post) else { continue };
            if !declares_int(init, counter) {
                continue;
            }
            let condition = unparen(condition);
            let Some(wants_up) = wants_up(condition, counter) else { continue };
            let body = clause.next_sibling().filter(|n| n.kind() == BLOCK);
            if wants_up == up || body.is_none_or(|b| may_change(b, counter.text())) {
                continue;
            }
            let (post_text, condition_text) = (one_line(cx, post), one_line(cx, condition));
            let name = one_line(cx, counter);
            let (moves, expected) = if up { ("up", "down") } else { ("down", "up") };
            cx.report(post, format!("`{post_text}` counts {moves}, but `{condition_text}` expects `{name}` to count {expected}"))
                .label(condition, "the loop condition")
                .emit();
        }
    }
}

/// Whether `init` is `counter := value` with a value that is an `int` by its form.
fn declares_int(init: SyntaxNode<'_>, counter: SyntaxNode<'_>) -> bool {
    let lists: Vec<SyntaxNode<'_>> = init.children().collect();
    match lists.as_slice() {
        [names, values] if init.kind() == SHORT_VAR_DECL => {
            let (mut names, mut values) = (names.children(), values.children());
            match (names.next(), values.next(), names.next(), values.next()) {
                (Some(name), Some(value), None, None) => same_tokens(name, counter) && is_int(value),
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether an expression is an `int` by its form: an integer literal, `len`, `cap` or a
/// conversion to `int`, or a sum or difference of those.
fn is_int(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let kind = expr.kind();
    if kind == LITERAL {
        return expr.first_token().is_some_and(|t| t.kind() == INT);
    }
    if kind == CALL_EXPR {
        return expr
            .first_child()
            .is_some_and(|f| f.kind() == NAME && [&b"len"[..], b"cap", b"int"].contains(&f.text()));
    }
    if kind == UNARY_EXPR {
        return operator(expr) == Some(MINUS) && expr.first_child().is_some_and(is_int);
    }
    kind == BINARY_EXPR
        && operator(expr).is_some_and(|op| op == PLUS || op == MINUS)
        && expr.children().all(is_int)
}

/// Whether a condition such as `i < n` or `n > i` ends the loop when `counter` grows, or
/// `None` if it does not compare the counter with a bound.
fn wants_up(condition: SyntaxNode<'_>, counter: SyntaxNode<'_>) -> Option<bool> {
    if condition.kind() != BINARY_EXPR {
        return None;
    }
    let less = match operator(condition)? {
        k if k == LT || k == LT_EQ => true,
        k if k == GT || k == GT_EQ => false,
        _ => return None,
    };
    let operands: Vec<SyntaxNode<'_>> = condition.children().map(unparen).collect();
    let [left, right] = operands.as_slice() else { return None };
    let is_counter = |n: SyntaxNode<'_>| n.kind() == NAME && same_tokens(n, counter);
    let mentions = |n: SyntaxNode<'_>| n.descendants().any(|d| d.kind() == NAME && same_tokens(d, counter));
    if is_counter(*left) && !mentions(*right) {
        Some(less)
    } else if is_counter(*right) && !mentions(*left) {
        Some(!less)
    } else {
        None
    }
}
