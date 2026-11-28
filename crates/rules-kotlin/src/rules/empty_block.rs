use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// An empty block does nothing and usually means that code was lost, or that a condition is
/// checked without consequence. A comment inside saying why the block is empty is accepted.
/// Empty `catch` blocks have a rule of their own, and empty function bodies are left alone, as
/// they often implement an interface on purpose.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an `if`, `else`, loop, `init`, `try` or `finally` block is empty",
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
        for block in cx.nodes_of(BLOCK) {
            if block.first_child().is_some() || has_comment(block) {
                continue;
            }
            let Some(owner) = block.parent() else { continue };
            let what = match owner.kind() {
                IF_EXPR => {
                    let is_else = owner
                        .child_token(ELSE_KW)
                        .is_some_and(|e| e.text_range().start < block.text_range().start);
                    if is_else { "else branch" } else { "if branch" }
                }
                FOR_STMT | WHILE_STMT | DO_WHILE_STMT => "loop body",
                INIT_BLOCK => "initializer",
                FINALLY_CLAUSE => "finally block",
                TRY_EXPR => "try block",
                _ => continue,
            };
            cx.report(block, format!("the {what} is empty")).emit();
        }
    }
}

/// Whether a node holds a comment.
fn has_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens().any(|t| t.leading_trivia().any(|p| p.class() == tx0_syntax::TriviaClass::Comment))
}
