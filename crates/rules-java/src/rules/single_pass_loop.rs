use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BLOCK, BREAK_STMT, CONTINUE_STMT, FOR_STMT, FOREACH_STMT, LABELED_STMT, NAME_TOKENS, RETURN_STMT,
    THROW_STMT, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{LOOPS, is_body};

/// A loop whose body always ends in `break`, `return` or `throw`, with no `continue`, runs
/// its body at most once: it is an `if` written as a loop. Either the jump was meant to be
/// conditional, which is a bug, or the loop only takes the first element, which an `if`
/// or `iterator().next()` says more plainly.
pub(crate) struct SinglePassLoop(RuleInfo);

impl SinglePassLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-pass-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop body always ends in `break`, `return` or `throw`, so it runs at most once",
        ))
    }
}

impl Default for SinglePassLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SinglePassLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut loops: Vec<_> =
            cx.nodes_of(WHILE_STMT).chain(cx.nodes_of(FOR_STMT)).chain(cx.nodes_of(FOREACH_STMT)).collect();
        loops.sort_by_key(|n| n.text_range().start);
        for stmt in loops {
            let Some(body) = stmt.children().last().filter(|b| b.kind() == BLOCK) else { continue };
            let Some(last) = body.children().last() else { continue };
            if ![BREAK_STMT, RETURN_STMT, THROW_STMT].contains(&last.kind()) {
                continue;
            }
            if last.kind() == BREAK_STMT && last.child_tokens().any(|t| NAME_TOKENS.contains(t.kind())) {
                continue;
            }
            if continues(stmt, body) {
                continue;
            }
            let keyword =
                String::from_utf8_lossy(last.first_token().map_or(&b""[..], |t| t.text())).into_owned();
            cx.report(last, format!("this loop runs at most once: its body always ends in `{keyword}`"))
                .label(stmt, "the loop")
                .emit();
        }
    }
}

/// Whether a `continue` in the body goes to the next pass of this loop.
fn continues(stmt: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    let label = stmt.parent().filter(|p| p.kind() == LABELED_STMT).and_then(SyntaxNode::first_token);
    body.descendants().filter(|n| n.kind() == CONTINUE_STMT).any(|c| {
        if c.ancestors().take_while(|a| *a != stmt).any(is_body) {
            return false;
        }
        if let Some(target) = c.child_tokens().find(|t| NAME_TOKENS.contains(t.kind())) {
            return label.is_some_and(|l| l.text() == target.text());
        }
        c.ancestors().find(|a| LOOPS.contains(&a.kind())) == Some(stmt)
    })
}
