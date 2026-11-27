use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BLOCK, BREAK_STMT, CASE_CLAUSE, COMM_CLAUSE, CONTINUE_STMT, EXPR_STMT, GOTO_STMT, LABELED_STMT, NAME,
    SELECT_STMT, SEND_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{arguments, is_builtin_call, may_change, statement_call, statements, unparen};

/// `close(ch)` followed by `ch <- v` or another `close(ch)`: both panic on a closed
/// channel. Usually the close came too early, or two paths of a function both close.
///
/// The later statement must be in the same block as the `close`, after it, with no
/// statement in between that assigns the channel variable or contains a jump, a label or a
/// `select`. The channel must be a variable, and `close` the builtin.
pub(crate) struct UseAfterClose(RuleInfo);

impl UseAfterClose {
    pub(crate) fn new() -> Self {
        Self(info(
            "use-after-close",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a channel is sent to or closed again after it was closed",
        ))
    }
}

impl Default for UseAfterClose {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UseAfterClose {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for kind in [BLOCK, CASE_CLAUSE, COMM_CLAUSE] {
            for list in cx.nodes_of(kind) {
                let stmts = statements(list);
                for (i, stmt) in stmts.iter().enumerate() {
                    let Some(channel) = closed_channel(&scopes, *stmt) else { continue };
                    let target = scopes.resolve(channel);
                    if !matches!(target, Target::Decl(_)) {
                        continue;
                    }
                    for later in &stmts[i + 1..] {
                        let again =
                            closed_channel(&scopes, *later).is_some_and(|c| scopes.resolve(c) == target);
                        let sent = later.kind() == SEND_STMT
                            && later
                                .first_child()
                                .map(unparen)
                                .is_some_and(|c| c.kind() == NAME && scopes.resolve(c) == target);
                        if again || sent {
                            let name = String::from_utf8_lossy(channel.text()).into_owned();
                            let what = if again { "closing it again" } else { "sending to it" };
                            cx.report(*later, format!("`{name}` is already closed, so {what} panics"))
                                .label(*stmt, "closed here")
                                .emit();
                            break;
                        }
                        if may_change(*later, channel.text()) || jumps(*later) {
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// The channel variable that a statement `close(ch)` closes.
fn closed_channel<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let call = statement_call(stmt)?;
    if !is_builtin_call(scopes, call, "close") {
        return None;
    }
    let [channel] = arguments(call)[..] else { return None };
    let channel = unparen(channel);
    (channel.kind() == NAME).then_some(channel)
}

/// Whether a statement may leave the straight line of its block.
fn jumps(stmt: SyntaxNode<'_>) -> bool {
    std::iter::once(stmt)
        .chain(stmt.descendants())
        .any(|n| [BREAK_STMT, CONTINUE_STMT, GOTO_STMT, LABELED_STMT, SELECT_STMT].contains(&n.kind()))
}
