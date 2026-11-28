use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// Code after `return`, `throw`, `break` or `continue` in the same block never runs. It is
/// either dead and can go, or the jump was meant to be conditional. Only the first unreachable
/// statement of a block is reported.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreachable-code",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a statement follows a `return`, `throw`, `break` or `continue` and never runs",
        ))
    }
}

impl Default for UnreachableCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [BLOCK, LAMBDA_EXPR] {
            for container in cx.nodes_of(kind) {
                let statements = statements(container);
                let jump = statements.iter().position(|s| {
                    let s = strip_labels(*s);
                    matches!(s.kind(), RETURN_EXPR | THROW_EXPR | BREAK_EXPR | CONTINUE_EXPR)
                });
                let Some(at) = jump else { continue };
                let Some(next) = statements.get(at + 1) else { continue };
                if recovered(container) {
                    continue;
                }
                let jumped =
                    strip_labels(statements[at]).first_token().map_or("return", token_text).to_owned();
                cx.report(*next, format!("this code never runs: it follows `{jumped}`"))
                    .label(statements[at], "control leaves here")
                    .emit();
            }
        }
    }
}

/// The statement under any annotations.
fn strip_labels(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    if node.kind() == ANNOTATED_EXPR {
        return node.children().last().unwrap_or(node);
    }
    node
}
