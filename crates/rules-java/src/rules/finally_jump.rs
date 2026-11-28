use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BREAK_STMT, CONTINUE_STMT, FINALLY_CLAUSE, LABELED_STMT, NAME_TOKENS, RETURN_STMT, SWITCH_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{LOOPS, is_body, recovered};

/// `return`, `break` or `continue` that leaves a `finally` block discards whatever the
/// `try` block was doing when the `finally` block began: an exception it threw is lost, and
/// so is the value it returned.
///
/// A jump to a loop or label inside the `finally` block stays within it and is fine. A
/// `throw` also replaces an exception, but is often how cleanup reports its own failure,
/// and is left alone.
pub(crate) struct FinallyJump(RuleInfo);

impl FinallyJump {
    pub(crate) fn new() -> Self {
        Self(info(
            "finally-jump",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`return`, `break` or `continue` leaves a `finally` block",
        ))
    }
}

impl Default for FinallyJump {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinallyJump {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT, BREAK_STMT, CONTINUE_STMT]).text(&["finally"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("finally") {
            return;
        }
        for stmt in crate::syntax::nodes_of_kinds(cx, &[RETURN_STMT, BREAK_STMT, CONTINUE_STMT]) {
            let kind = stmt.kind();
            if ![RETURN_STMT, BREAK_STMT, CONTINUE_STMT].contains(&kind) {
                continue;
            }
            let Some(finally) = leaves_finally(stmt) else { continue };
            if recovered(stmt) {
                continue;
            }
            let keyword =
                String::from_utf8_lossy(stmt.first_token().map_or(&b""[..], |t| t.text())).into_owned();
            cx.report(
                stmt,
                format!("`{keyword}` leaves a `finally` block, discarding any exception being thrown"),
            )
            .label(finally, "the `finally` block")
            .emit();
        }
    }
}

/// The `finally` clause a jump leaves, if it leaves one.
fn leaves_finally(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = stmt.kind();
    let label = stmt.child_tokens().find(|t| NAME_TOKENS.contains(t.kind()));
    for ancestor in stmt.ancestors() {
        if is_body(ancestor) {
            return None;
        }
        if ancestor.kind() == FINALLY_CLAUSE {
            return Some(ancestor);
        }
        if kind == RETURN_STMT {
            continue;
        }
        let target = match label {
            Some(label) => {
                ancestor.kind() == LABELED_STMT
                    && ancestor.first_token().is_some_and(|t| t.text() == label.text())
            }
            None if kind == BREAK_STMT => LOOPS.contains(&ancestor.kind()) || ancestor.kind() == SWITCH_STMT,
            None => LOOPS.contains(&ancestor.kind()),
        };
        if target {
            return None;
        }
    }
    None
}
