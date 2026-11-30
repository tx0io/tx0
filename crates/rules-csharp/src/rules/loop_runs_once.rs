use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG, BLOCK, BREAK_STMT, CONTINUE_STMT, DO_STMT, FALSE_KW, FOR_STMT, GOTO_STMT, OUT_KW, RETURN_STMT,
    THROW_STMT, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{BODIES, Call, LOOPS, bool_value, report_token, unparen};

/// A `for`, `while` or `do` loop whose body ends in `break`, `return` or `throw`, with no
/// `continue` that could start another pass, runs its body at most once. Either the jump
/// was meant to be conditional, or the loop is an `if` in disguise. `foreach` is left alone,
/// as returning from its first pass is a common way to take the first element of a
/// sequence, and so is `do { ... } while (false)`, a block that `break` can leave. For the
/// same reason `while (true)` and `while` loops whose condition fetches the next item, as
/// `reader.Read()`, `MoveNext()` or a `Try` method with an `out` argument, are left alone.
pub(crate) struct LoopRunsOnce(RuleInfo);

impl LoopRunsOnce {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-runs-once",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a loop body always ends in a jump out of the loop, so it runs at most once",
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
        for kind in [FOR_STMT, WHILE_STMT, DO_STMT] {
            for stmt in cx.nodes_of(kind) {
                let body = if kind == DO_STMT { stmt.first_child() } else { stmt.children().last() };
                let Some(body) = body else { continue };
                if kind == DO_STMT
                    && stmt
                        .children()
                        .last()
                        .map(unparen)
                        .and_then(SyntaxNode::first_token)
                        .is_some_and(|t| t.kind() == FALSE_KW)
                {
                    continue;
                }
                if kind == WHILE_STMT && stmt.children().next().is_some_and(fetches) {
                    continue;
                }
                let last = if body.kind() == BLOCK { body.children().last() } else { Some(body) };
                let Some(last) = last else { continue };
                let jump = match last.kind() {
                    k if k == BREAK_STMT => "break",
                    k if k == RETURN_STMT => "return",
                    k if k == THROW_STMT => "throw",
                    _ => continue,
                };
                if restarts(stmt, body) {
                    continue;
                }
                let Some(keyword) = stmt.first_token() else { continue };
                report_token(
                    cx,
                    keyword,
                    stmt,
                    format!("this loop ends every pass with `{jump}`, so it runs at most once"),
                )
                .label(last, "always reached")
                .note("make the jump conditional, or replace the loop with an `if`")
                .emit();
            }
        }
    }
}

/// Whether the condition of a `while` loop is `true` or fetches the next item, as in
/// `while (reader.Read())` or `while (queue.TryDequeue(out var item))`: such a loop that
/// stops after its first pass is the usual way to take the first item, if there is one.
fn fetches(condition: SyntaxNode<'_>) -> bool {
    if bool_value(condition) == Some(true) {
        return true;
    }
    condition.descendants().any(|n| {
        if n.kind() == ARG {
            return n.child_tokens().any(|t| t.kind() == OUT_KW);
        }
        Call::of(n).is_some_and(|call| {
            let name = call.name.text();
            name.starts_with(b"Try")
                || matches!(name, b"Read" | b"ReadAsync" | b"MoveNext" | b"MoveNextAsync" | b"Next" | b"Any")
        })
    })
}

/// Whether the body has a `continue` of this loop, or a `goto` that may jump back into it.
fn restarts(stmt: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    body.descendants().any(|n| {
        let kind = n.kind();
        if kind == GOTO_STMT {
            return true;
        }
        kind == CONTINUE_STMT
            && n.ancestors()
                .take_while(|a| !BODIES.contains(&a.kind()))
                .find(|a| LOOPS.contains(&a.kind()))
                .is_some_and(|l| l.id() == stmt.id())
    })
}
