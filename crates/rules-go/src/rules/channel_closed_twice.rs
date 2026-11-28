use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, EXPR_STMT, SEND_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{
    arguments, is_builtin_call, may_change, may_vary, same_tokens, statement_call, statements,
};

/// ```go
/// close(done)
/// ...
/// close(done)   // or: done <- struct{}{}
/// ```
/// Closing a channel that is already closed panics, and so does sending on it. Within one
/// block, the second statement always runs after the first.
///
/// Reported is a `close` of a channel, or a send on it, that follows a `close` of the
/// same channel, written the same way and free of calls, in the same block, when nothing
/// between them assigns the channel.
pub(crate) struct ChannelClosedTwice(RuleInfo);

impl ChannelClosedTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "channel-closed-twice",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a channel is closed again, or sent on, after it was closed, which panics",
        ))
    }
}

impl Default for ChannelClosedTwice {
    fn default() -> Self {
        Self::new()
    }
}

/// The channel that a statement closes.
fn closed<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let call = statement_call(stmt)?;
    if !is_builtin_call(scopes, call, "close") {
        return None;
    }
    let [channel] = arguments(call)[..] else { return None };
    (!may_vary(channel)).then_some(channel)
}

impl Rule for ChannelClosedTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("close(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for block in cx.nodes_of(BLOCK) {
            let mut open: Vec<SyntaxNode<'_>> = Vec::new();
            for stmt in statements(block) {
                let used = if let Some(channel) = closed(&scopes, stmt) {
                    Some((channel, "the channel was closed above; closing it again panics"))
                } else if stmt.kind() == SEND_STMT {
                    stmt.first_child().map(|c| (c, "the channel was closed above; sending on it panics"))
                } else {
                    None
                };
                open.retain(|c| !may_change(stmt, c.text()));
                if let Some((channel, message)) = used {
                    if open.iter().any(|c| same_tokens(*c, channel)) {
                        cx.report(stmt, message).emit();
                    } else if stmt.kind() == EXPR_STMT {
                        open.push(channel);
                    }
                }
            }
        }
    }
}
