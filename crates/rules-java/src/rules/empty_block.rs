use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BLOCK, DO_STMT, EMPTY_STMT, FINALLY_CLAUSE, FOR_STMT, FOREACH_STMT, IF_STMT, INITIALIZER, METHOD_CALL,
    SWITCH_BLOCK, SWITCH_STMT, SYNCHRONIZED_STMT, TRY_STMT, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{empty_block, has_comment};

/// An empty block where code belongs, as `if (ready) {}` or `finally {}`, is unfinished
/// work or a leftover: it does nothing and suggests that something happens there. An `if`
/// whose body is a lone `;` runs the next statement unconditionally.
///
/// Reported are the empty bodies of `if`, `else`, `for`, `synchronized`, `try`, `finally`,
/// `switch` and initializer blocks, and the empty statement as the body of an `if`. A
/// comment inside a block says that it is empty on purpose and keeps it from being reported.
/// Loops whose condition calls a method can do their work there, and are left alone;
/// `catch` clauses have rules of their own.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a control statement or initializer has an empty body",
        ))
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

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for block in cx.nodes_of(BLOCK) {
            if !empty_block(block) {
                continue;
            }
            let Some(parent) = block.parent() else { continue };
            let what = match parent.kind() {
                k if k == IF_STMT => {
                    if parent.children().nth(2) == Some(block) {
                        "`else`"
                    } else {
                        "`if`"
                    }
                }
                k if k == FOR_STMT || k == FOREACH_STMT || k == WHILE_STMT || k == DO_STMT => {
                    if calls_in_head(parent, block) {
                        continue;
                    }
                    "loop"
                }
                k if k == SYNCHRONIZED_STMT => "`synchronized`",
                k if k == TRY_STMT => "`try`",
                k if k == FINALLY_CLAUSE => "`finally`",
                k if k == INITIALIZER => "initializer",
                _ => continue,
            };
            found.push((block, format!("the {what} block is empty")));
        }
        for stmt in cx.nodes_of(EMPTY_STMT) {
            let parent = stmt.parent();
            if parent.is_some_and(|p| p.kind() == IF_STMT && p.children().nth(1) == Some(stmt)) {
                found.push((stmt, "the body of this `if` is an empty statement".to_owned()));
            }
        }
        for switch in cx.nodes_of(SWITCH_STMT) {
            let block = switch.child(SWITCH_BLOCK);
            if block.is_some_and(|b| b.first_child().is_none() && !has_comment(b)) {
                found.push((switch, "the `switch` has no cases".to_owned()));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether the parts of a loop other than its body call a method, which can be the work.
fn calls_in_head(lp: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    lp.children().filter(|c| *c != body).any(|c| c.descendants().any(|d| d.kind() == METHOD_CALL))
}
