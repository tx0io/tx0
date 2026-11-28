use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ASSIGN_EXPR, BINARY_EXPR, FOR_INIT, FOR_STMT, FOR_UPDATE, INT_LITERAL, LITERAL, MINUS2, NAME_REF, PLUS2,
    POSTFIX_EXPR, PREFIX_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{int_literal, one_line, operation, recovered, unparen};
use crate::types::{Type, variable_type};

/// `for (int i = 0; i < n; i--)`: a loop whose update moves the counter away from the
/// bound of its condition runs until the counter overflows, or not at all. Usually the
/// comparison or the step was copied from a loop that went the other way.
///
/// The condition must compare the counter itself with a bound that does not mention it,
/// the update must be `++`, `--`, or `+=` or `-=` with a positive integer literal, and the
/// counter must be an `int` or `long` that the initializer declares or assigns. Nothing in
/// the loop may assign the counter.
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
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(FOR_STMT) {
            let (Some(init), Some(update)) = (stmt.child(FOR_INIT), stmt.child(FOR_UPDATE)) else { continue };
            let Some(condition) = stmt.children().find(|c| c.kind() == BINARY_EXPR) else { continue };
            let mut steps = update.children();
            let (Some(step_expr), None) = (steps.next(), steps.next()) else { continue };
            let Some((counter, up)) = step(step_expr) else { continue };
            let Some(wants_up) = wants_up(condition, counter.text()) else { continue };
            if wants_up == up || recovered(stmt) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(counter) else { continue };
            let declared_here = var.node.ancestors().any(|a| a == init);
            let assigned_here = init.children().any(|c| {
                c.kind() == ASSIGN_EXPR
                    && operation(c)
                        .is_some_and(|op| op.operator == "=" && unparen(op.left).text() == counter.text())
            });
            let integer = matches!(variable_type(scopes, var), Some(Type::Int | Type::Long));
            if !integer || !(declared_here || assigned_here) {
                continue;
            }
            let range = stmt.text_range();
            let skip = [init.text_range(), update.text_range()];
            let assigned = scopes.references(var).any(|token| {
                let at = token.text_range().start;
                range.start <= at
                    && at < range.end
                    && !skip.iter().any(|r| r.start <= at && at < r.end)
                    && writes(token.parent())
            });
            if assigned {
                continue;
            }
            let (step_text, condition_text) = (one_line(cx, step_expr), one_line(cx, condition));
            let name = one_line(cx, counter);
            let (moves, expected) = if up { ("up", "down") } else { ("down", "up") };
            cx.report(
                step_expr,
                format!("`{step_text}` counts {moves}, but `{condition_text}` expects `{name}` to count {expected}"),
            )
            .label(condition, "the loop condition")
            .emit();
        }
    }
}

/// The counter that an update steps, and whether upwards: `i++` and `i += 2` step up,
/// `i--` and `i -= 2` down. Steps other than positive integer literals are left out, since
/// their sign is not known.
fn step(update: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, bool)> {
    let update = unparen(update);
    let kind = update.kind();
    if kind == POSTFIX_EXPR || kind == PREFIX_EXPR {
        let target = unparen(update.first_child()?);
        let up = match update.child_tokens().next()?.kind() {
            k if k == PLUS2 => true,
            k if k == MINUS2 => false,
            _ => return None,
        };
        return (target.kind() == NAME_REF).then_some((target, up));
    }
    let op = operation(update).filter(|_| kind == ASSIGN_EXPR)?;
    let up = match op.operator {
        "+=" => true,
        "-=" => false,
        _ => return None,
    };
    let amount = unparen(op.right);
    let digits = amount.first_token().filter(|t| amount.kind() == LITERAL && t.kind() == INT_LITERAL)?;
    if int_literal(digits.text()).is_none_or(|(value, _)| value <= 0) {
        return None;
    }
    let target = unparen(op.left);
    (target.kind() == NAME_REF).then_some((target, up))
}

/// Whether a condition such as `i < n` or `n > i` ends the loop when the counter grows, or
/// `None` if it does not compare the counter with a bound.
fn wants_up(condition: SyntaxNode<'_>, counter: &[u8]) -> Option<bool> {
    let op = operation(condition)?;
    let less = match op.operator {
        "<" | "<=" => true,
        ">" | ">=" => false,
        _ => return None,
    };
    let (left, right) = (unparen(op.left), unparen(op.right));
    let is_counter = |n: SyntaxNode<'_>| n.kind() == NAME_REF && n.text() == counter;
    let mentions = |n: SyntaxNode<'_>| n.descendants().any(|d| d.kind() == NAME_REF && d.text() == counter);
    if is_counter(left) && !mentions(right) {
        Some(less)
    } else if is_counter(right) && !mentions(left) {
        Some(!less)
    } else {
        None
    }
}

/// Whether a name is assigned, incremented or decremented where it stands.
fn writes(name: SyntaxNode<'_>) -> bool {
    let Some(parent) = name.parent() else { return false };
    let kind = parent.kind();
    (kind == ASSIGN_EXPR && parent.first_child() == Some(name))
        || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
            && parent.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
}
