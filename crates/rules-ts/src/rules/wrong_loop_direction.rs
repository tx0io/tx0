use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};
use tx0_ts::kind::{
    ASSIGN_EXPR, BINARY_EXPR, DECLARATOR, FOR_STMT, IDENT, LITERAL, MINUS2, NAME, NAME_REF, NUMBER, PLUS2,
    POSTFIX_EXPR, PREFIX_EXPR, R_PAREN, SEMICOLON, VAR_DECL,
};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{number_value, one_line, operation, recovered, unparen};

/// `for (let i = 0; i < n; i--)`: a loop whose update moves the counter away from the
/// bound of its condition runs forever, or not at all. Usually the comparison or the step
/// was copied from a loop that went the other way.
///
/// The condition must compare the counter itself with a bound that does not mention it,
/// the update must be `++`, `--`, or `+=` or `-=` with a positive number, and the
/// initializer must declare or assign the counter. Nothing in the loop may assign the
/// counter, which must be a variable the file declares.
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
            let [Some(init), Some(condition), Some(update)] = head(stmt) else { continue };
            let Some((counter, up)) = step(update) else { continue };
            let name = counter.text();
            let condition = unparen(condition);
            let Some(wants_up) = wants_up(condition, name) else { continue };
            if wants_up == up || !sets(init, name) || recovered(stmt) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(counter) else { continue };
            let range = stmt.text_range();
            let update_range = update.text_range();
            let assigned = scopes.references(var).any(|r| {
                let at = r.token.text_range().start;
                r.access.writes()
                    && range.start <= at
                    && at < range.end
                    && !(update_range.start <= at && at < update_range.end)
                    && !(init.text_range().start <= at && at < init.text_range().end)
            });
            if assigned {
                continue;
            }
            let (update_text, condition_text) = (one_line(cx, update), one_line(cx, condition));
            let counter_text = one_line(cx, counter);
            let (moves, expected) = if up { ("up", "down") } else { ("down", "up") };
            cx.report(
                update,
                format!("`{update_text}` counts {moves}, but `{condition_text}` expects `{counter_text}` to count {expected}"),
            )
            .label(condition, "the loop condition")
            .emit();
        }
    }
}

/// The initializer, condition and update of a `for` statement, each if present.
fn head(stmt: SyntaxNode<'_>) -> [Option<SyntaxNode<'_>>; 3] {
    let mut parts = [None; 3];
    let mut at = 0;
    for element in stmt.elements() {
        match element {
            Element::Node(node) => {
                if let Some(part) = parts.get_mut(at) {
                    *part = Some(node);
                }
            }
            Element::Token(token) if token.kind() == SEMICOLON => at += 1,
            Element::Token(token) if token.kind() == R_PAREN => break,
            Element::Token(_) => {}
        }
    }
    parts
}

/// The counter that an update steps, and whether upwards: `i++` and `i += 2` step up,
/// `i--` and `i -= 2` down. Steps other than positive number literals are left out, since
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
    if kind != ASSIGN_EXPR {
        return None;
    }
    let op = operation(update)?;
    let up = match op.operator {
        "+=" => true,
        "-=" => false,
        _ => return None,
    };
    let amount = unparen(op.right);
    let number = amount.first_token().filter(|t| amount.kind() == LITERAL && t.kind() == NUMBER)?;
    if !number_value(number.text()).is_some_and(|v| v > 0.0) {
        return None;
    }
    let target = unparen(op.left);
    (target.kind() == NAME_REF).then_some((target, up))
}

/// Whether a condition such as `i < n` or `n > i` ends the loop when the counter grows, or
/// `None` if it does not compare the counter with a bound.
fn wants_up(condition: SyntaxNode<'_>, counter: &[u8]) -> Option<bool> {
    if condition.kind() != BINARY_EXPR {
        return None;
    }
    let op = operation(condition)?;
    let less = match op.operator {
        "<" | "<=" => true,
        ">" | ">=" => false,
        _ => return None,
    };
    let (left, right) = (unparen(op.left), unparen(op.right));
    let is_counter = |n: SyntaxNode<'_>| n.kind() == NAME_REF && n.text() == counter;
    let mentions = |n: SyntaxNode<'_>| n.tokens().any(|t| t.kind() == IDENT && t.text() == counter);
    if is_counter(left) && !mentions(right) {
        Some(less)
    } else if is_counter(right) && !mentions(left) {
        Some(!less)
    } else {
        None
    }
}

/// Whether the initializer of a loop declares the counter or assigns it.
fn sets(init: SyntaxNode<'_>, counter: &[u8]) -> bool {
    if init.kind() == VAR_DECL {
        return init
            .children()
            .filter(|d| d.kind() == DECLARATOR)
            .any(|d| d.first_child().is_some_and(|n| n.kind() == NAME && n.text() == counter));
    }
    let init = unparen(init);
    init.kind() == ASSIGN_EXPR
        && operation(init).is_some_and(|op| op.operator == "=" && unparen(op.left).text() == counter)
}
