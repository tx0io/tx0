use tx0_c::kind::{
    BREAK_STMT, COMPOUND_STMT, CONTINUE_STMT, DO_STMT, FOR_STMT, GOTO_STMT, RETURN_STMT, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `for (i = 0; i < n; i++) { if (ok(i)) found = i; break; }`: the body ends with an
/// unconditional `break`, `return` or `goto` and has no `continue`, so the loop never
/// reaches its second pass, and the update and the condition run once at most. Often the
/// `break` belongs inside the `if` above it.
///
/// The jump must come right after an `if` without braces or `else`, where it looks as if
/// it belonged to the `if`; loops without a condition, which are left this way on purpose,
/// are left alone.
pub(crate) struct LoopRunsOnce(RuleInfo);

impl LoopRunsOnce {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-runs-once",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the body of a `for` or `while` loop always leaves the loop at its end, so it runs at most once",
        ))
    }
}

impl Default for LoopRunsOnce {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopRunsOnce {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = crate::scope::Scopes::of(cx);
        let mut loops: Vec<SyntaxNode<'_>> = cx.nodes_of(FOR_STMT).collect();
        loops.extend(cx.nodes_of(WHILE_STMT));
        loops.sort_by_key(|l| l.text_range().start);
        for stmt in loops {
            let Some(body) = stmt.children().last().filter(|b| b.kind() == COMPOUND_STMT) else { continue };
            let Some(last) = body.children().last() else { continue };
            if ![BREAK_STMT, RETURN_STMT, GOTO_STMT].contains(&last.kind())
                || body.children().count() < 2
                || !super::as_written(&scopes, last)
            {
                continue;
            }
            // A `continue` that belongs to this loop starts another pass.
            let continues = body.descendants().any(|n| {
                n.kind() == CONTINUE_STMT
                    && n.ancestors().find(|a| [FOR_STMT, WHILE_STMT, DO_STMT].contains(&a.kind()))
                        == Some(stmt)
            });
            // A label in the body can be reached from elsewhere.
            let labelled = body.descendants().any(|n| n.kind() == tx0_c::kind::LABEL);
            if continues || labelled || crate::syntax::has_directive(body) || endless(stmt) {
                continue;
            }
            // The `if` right before, without braces or `else`, which the jump likely belongs to.
            let children: Vec<SyntaxNode<'_>> = body.children().collect();
            let before = children[children.len() - 2];
            let unbraced_if = before.kind() == tx0_c::kind::IF_STMT
                && before.child_token(tx0_c::kind::ELSE_KW).is_none()
                && before.children().nth(1).is_some_and(|b| b.kind() != COMPOUND_STMT);
            if !unbraced_if {
                continue;
            }
            let what =
                String::from_utf8_lossy(last.first_token().map_or(&b""[..], |t| t.text())).into_owned();
            cx.report(last, format!("this `{what}` ends every pass, so the loop runs at most once")).emit();
        }
    }
}

/// Whether a loop has no condition or a constant true one, as `for (;;)` and `while (1)`.
fn endless(stmt: SyntaxNode<'_>) -> bool {
    if stmt.kind() == WHILE_STMT {
        return stmt.first_child().is_some_and(|c| crate::facts::constant(c).is_some_and(|v| v != 0));
    }
    let head: Vec<_> = stmt.elements().take_while(|e| e.kind() != tx0_c::kind::R_PAREN).skip(2).collect();
    // `for ( init ; cond ; step )`: the condition is the node after the first semicolon,
    // which a declaration in the head holds.
    let mut seen = 0;
    for element in head {
        let kind = element.kind();
        if kind == tx0_c::kind::SEMICOLON || kind == tx0_c::kind::DECLARATION {
            seen += 1;
            continue;
        }
        if seen == 1 {
            return element.into_node().and_then(crate::facts::constant).is_some_and(|v| v != 0);
        }
    }
    true
}
