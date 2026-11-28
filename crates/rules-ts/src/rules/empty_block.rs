use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BLOCK, CASE_CLAUSE, DEFAULT_CLAUSE, FINALLY_CLAUSE, IF_STMT, MODULE_BLOCK, SOURCE_FILE, STATIC_BLOCK,
    SWITCH_STMT, TRY_STMT,
};

use super::info;
use crate::syntax::{contains_comment, recovered, statements};

/// `if (ready) {}`, `try { ... } finally {}`, `switch (x) {}`: a block with nothing in it
/// does nothing, which usually means code was left out or removed and the shell kept.
///
/// Blocks with a comment inside say why they are empty and are left alone. So are the
/// bodies of functions and loops, where an empty body is a common way to write a no-op or a
/// loop that does its work in its head, and `catch` clauses, which `empty-catch` covers.
/// An empty `if` branch followed by an `else` is reported too: the condition is better
/// negated.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info("empty-block", Tier::Recommended, Level::Warning, &["smell"], "a block is empty"))
    }
}

impl Default for EmptyBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BLOCK, SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            let Some(parent) = block.parent() else { continue };
            let what = match parent.kind() {
                k if k == IF_STMT => "this branch",
                k if k == TRY_STMT => "this `try` block",
                k if k == FINALLY_CLAUSE => "this `finally` block",
                k if k == STATIC_BLOCK => "this static block",
                k if [BLOCK, SOURCE_FILE, MODULE_BLOCK, CASE_CLAUSE, DEFAULT_CLAUSE].contains(&k) => {
                    "this block"
                }
                _ => continue,
            };
            if !empty(block) || recovered(block) {
                continue;
            }
            cx.report(block, format!("{what} is empty")).emit();
        }
        for switch in cx.nodes_of(SWITCH_STMT) {
            let clauses = switch.children().any(|c| c.kind() == CASE_CLAUSE || c.kind() == DEFAULT_CLAUSE);
            if clauses || contains_comment(switch) || recovered(switch) {
                continue;
            }
            cx.report(switch, "this `switch` has no cases").emit();
        }
    }
}

fn empty(block: SyntaxNode<'_>) -> bool {
    statements(block).next().is_none() && !contains_comment(block)
}
