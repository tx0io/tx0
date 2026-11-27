use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{operation, unparen, variable_name};

/// `for ($i = 0; $i < $n; $i--)`: the update moves the counter away from the bound, so the
/// loop runs until the counter overflows or never ends. The update was meant to go the
/// other way.
pub(crate) struct WrongLoopDirection(RuleInfo);

impl WrongLoopDirection {
    pub(crate) fn new() -> Self {
        Self(info(
            "wrong-loop-direction",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a for loop's update moves its counter away from the bound of its condition",
        ))
    }
}

/// The direction an update moves the variable `name`: +1, -1 or 0 when unknown.
fn direction(update: SyntaxNode<'_>, name: &str) -> i32 {
    let update = unparen(update);
    let target = update.first_child().and_then(variable_name);
    if target != Some(name) {
        return 0;
    }
    match update.kind() {
        POSTFIX_EXPR => match update.last_token().map(tx0_syntax::SyntaxToken::kind) {
            Some(PLUS2) => 1,
            Some(MINUS2) => -1,
            _ => 0,
        },
        ASSIGN_EXPR => match update.child_tokens().next().map(tx0_syntax::SyntaxToken::kind) {
            Some(PLUS_EQ) => sign(update.children().nth(1)),
            Some(MINUS_EQ) => -sign(update.children().nth(1)),
            _ => 0,
        },
        _ => 0,
    }
}

fn sign(value: Option<SyntaxNode<'_>>) -> i32 {
    match value.and_then(crate::syntax::int_value) {
        Some(v) if v > 0 => 1,
        Some(v) if v < 0 => -1,
        _ => 0,
    }
}

impl Rule for WrongLoopDirection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            let (Some(cond), Some(update)) = (stmt.child(FOR_COND), stmt.child(FOR_UPDATE)) else { continue };
            let conds: Vec<_> = cond.children().collect();
            let updates: Vec<_> = update.children().collect();
            let ([c], [u]) = (conds.as_slice(), updates.as_slice()) else { continue };
            let Some(op) = operation(unparen(*c)) else { continue };
            let (name, upward) = match (variable_name(op.left), variable_name(op.right), op.op.kind()) {
                (Some(n), _, LT | LT_EQ) | (None, Some(n), GT | GT_EQ) => (n, true),
                (Some(n), _, GT | GT_EQ) | (None, Some(n), LT | LT_EQ) => (n, false),
                _ => continue,
            };
            let moves = direction(*u, name);
            if moves == 0 || (moves > 0) == upward {
                continue;
            }
            let way = if upward { "down" } else { "up" };
            cx.report(*u, format!("`${name}` counts {way}, away from the bound of the condition"))
                .label(*c, "the condition")
                .note("the loop runs until the counter overflows or never ends")
                .emit();
        }
    }
}
