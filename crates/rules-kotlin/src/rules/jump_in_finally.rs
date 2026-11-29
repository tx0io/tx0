use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `return`, `break` or `continue` in a `finally` block replaces whatever the `try` was doing:
/// an exception thrown in the `try` is silently dropped, and a value it returned is replaced.
/// Jumps that stay inside a lambda, local function or loop within the `finally` block are left
/// alone.
pub(crate) struct JumpInFinally(RuleInfo);

impl JumpInFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-in-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `finally` block returns or jumps, which discards an exception in flight",
        ))
    }
}

impl Default for JumpInFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JumpInFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(FINALLY_CLAUSE) {
            for node in clause.descendants() {
                let kind = node.kind();
                if !matches!(kind, RETURN_EXPR | BREAK_EXPR | CONTINUE_EXPR) || !leaves_finally(clause, node)
                {
                    continue;
                }
                let word = node.first_token().map_or("return", token_text).to_owned();
                cx.report(node, format!("`{word}` in `finally` discards any exception thrown in the `try`"))
                    .emit();
            }
        }
    }
}

/// Whether a jump inside a `finally` clause leaves it: no function or lambda comes between,
/// and for `break` and `continue` without a label, no loop.
pub(crate) fn leaves_finally(clause: SyntaxNode<'_>, jump: SyntaxNode<'_>) -> bool {
    let labeled = jump.child_token(AT).is_some();
    for ancestor in jump.ancestors() {
        if ancestor.id() == clause.id() {
            return true;
        }
        match ancestor.kind() {
            FUN_DECL | ANON_FUN | LAMBDA_EXPR | CLASS_BODY => return false,
            FOR_STMT | WHILE_STMT | DO_WHILE_STMT if jump.kind() != RETURN_EXPR && !labeled => return false,
            _ => {}
        }
    }
    false
}
