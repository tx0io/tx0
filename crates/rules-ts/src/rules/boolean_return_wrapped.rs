use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BLOCK, ELSE_KW, IF_STMT, RETURN_STMT};

use super::{info, shape};
use crate::syntax::{Constant, constant};

/// `if (c) { return true; } else { return false; }` spends five lines on returning the
/// truth of `c`, which `return c;` says directly when `c` is a boolean, or `return
/// Boolean(c);` otherwise.
///
/// Both forms are found: with an `else`, and with the second `return` as the statement
/// right after the `if`. Each branch must be a single `return` of `true` or `false`,
/// directly or as the only statement of a block, and the two values must differ.
pub(crate) struct BooleanReturnWrapped(RuleInfo);

impl BooleanReturnWrapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-return-wrapped",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an if statement returns `true` in one branch and `false` in the other",
        ))
    }
}

impl Default for BooleanReturnWrapped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanReturnWrapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(IF_STMT) {
            let mut parts = statement.children().skip(1);
            let Some(then) = parts.next().and_then(returned_bool) else { continue };
            let otherwise = if statement.child_token(ELSE_KW).is_some() {
                parts.next().and_then(returned_bool)
            } else {
                statement.next_sibling().and_then(returned_bool)
            };
            if otherwise != Some(!then) {
                continue;
            }
            let Some(keyword) = statement.first_token() else { continue };
            let message = if then {
                "this `if` returns `true` or `false` by its condition; return the condition"
            } else {
                "this `if` returns `false` or `true` by its condition; return the negated condition"
            };
            cx.report_span(shape::span_of(keyword), crate::symbol(statement), message).emit();
        }
    }
}

/// The boolean that a statement returns, if it is `return true` or `return false`, alone
/// or as the only statement of a block.
fn returned_bool(statement: SyntaxNode<'_>) -> Option<bool> {
    let statement = if statement.kind() == BLOCK {
        let mut inside = statement.children();
        match (inside.next(), inside.next()) {
            (Some(only), None) => only,
            _ => return None,
        }
    } else {
        statement
    };
    if statement.kind() != RETURN_STMT {
        return None;
    }
    match constant(statement.first_child()?) {
        Some(Constant::Bool(value)) => Some(value),
        _ => None,
    }
}
