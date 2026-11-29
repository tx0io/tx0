use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, BLOCK, CALL_EXPR, EXPR_STMT, FUNC_LIT, INC_DEC_STMT, SHORT_VAR_DECL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{arguments, method_call, same_tokens, statement_call, statements};

/// ```go
/// s.mu.Lock()
/// n := len(s.items)
/// s.mu.Lock()
/// ```
/// The mutexes of `sync` are not reentrant: locking one that the same goroutine already
/// holds waits forever. A read lock taken twice can deadlock as well, as soon as a writer
/// waits in between, so it is reported too.
///
/// Reported is a `Lock` or `RLock` statement on the same receiver as an earlier one in the
/// same block, when the statements between them are plain assignments, declarations and
/// expression statements that call nothing but builtins such as `len` or `append` and
/// receive from no channel. Any other call might release the lock, and another goroutine
/// might while this one waits, so the search stops there.
pub(crate) struct DoubleLock(RuleInfo);

impl DoubleLock {
    pub(crate) fn new() -> Self {
        Self(info(
            "double-lock",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a mutex is locked again by the code that holds it, which blocks forever",
        ))
    }
}

impl Default for DoubleLock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleLock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BLOCK])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            let stmts = statements(block);
            let mut held: Option<SyntaxNode<'_>> = None;
            for stmt in stmts {
                if let Some(receiver) = lock(stmt) {
                    if let Some(first) = held.filter(|h| same_tokens(*h, receiver)) {
                        let shown = cx.text_of(receiver).to_owned();
                        cx.report(
                            stmt,
                            format!("`{shown}` is locked again while it is held, which blocks forever"),
                        )
                        .label(first, "locked here first")
                        .emit();
                        held = None;
                        continue;
                    }
                    held = Some(receiver);
                    continue;
                }
                if held.is_none() {
                    continue;
                }
                if !plain(stmt) {
                    held = None;
                }
            }
        }
    }
}

/// The receiver of a statement `x.Lock()` or `x.RLock()`.
fn lock(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let call = statement_call(stmt)?;
    match method_call(call)? {
        (receiver, b"Lock" | b"RLock") if arguments(call).is_empty() => Some(receiver),
        _ => None,
    }
}

/// Whether a statement is a plain one that leaves every lock alone.
fn plain(stmt: SyntaxNode<'_>) -> bool {
    if ![EXPR_STMT, ASSIGN_STMT, SHORT_VAR_DECL, INC_DEC_STMT].contains(&stmt.kind()) {
        return false;
    }
    // Another goroutine may release the lock while this one waits on a channel.
    let receives = stmt.tokens().any(|t| t.kind() == tx0_go::kind::ARROW);
    !receives && !stmt.descendants().any(|n| n.kind() == FUNC_LIT || (n.kind() == CALL_EXPR && !builtin(n)))
}

/// Whether a call is of a builtin that cannot release a lock, such as `len`. Any other
/// call might, so the search stops there.
fn builtin(call: SyntaxNode<'_>) -> bool {
    call.first_child().is_some_and(|f| {
        f.kind() == tx0_go::kind::NAME
            && matches!(
                f.text(),
                b"len" | b"cap" | b"append" | b"make" | b"new" | b"copy" | b"delete" | b"min" | b"max"
            )
    })
}
