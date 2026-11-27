use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{EMPTY_STMT, FOR_STMT, FOR_UPDATE, FOREACH_STMT, IF_STMT, R_PAREN, WHILE_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, TokenId};

use super::info;
use crate::syntax::may_vary;

/// In `if (ready); Start();` the `;` is the whole body of the `if`, and `Start()` runs
/// unconditionally. The same slip turns a loop into one that does nothing.
pub(crate) struct StraySemicolonBody(RuleInfo);

impl StraySemicolonBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "stray-semicolon-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an `if`, `while`, `for` or `foreach` is followed directly by `;`, so its body is empty",
        ))
    }
}

impl Default for StraySemicolonBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StraySemicolonBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx
            .nodes_of(IF_STMT)
            .chain(cx.nodes_of(WHILE_STMT))
            .chain(cx.nodes_of(FOR_STMT))
            .chain(cx.nodes_of(FOREACH_STMT))
        {
            let Some(body) = stmt.children().find(|c| c.kind() == EMPTY_STMT) else { continue };
            if stmt.kind() == FOR_STMT && (stmt.child(FOR_UPDATE).is_some() || stmt.children().any(may_vary))
            {
                continue;
            }
            if stmt.kind() == WHILE_STMT && stmt.first_child().is_some_and(may_vary) {
                continue;
            }
            let follows_header = body.prev_token_is_close_paren();
            if follows_header {
                cx.report(body, "this `;` is the whole body of the statement").emit();
            }
        }
    }
}

trait AfterHeader {
    fn prev_token_is_close_paren(self) -> bool;
}

impl AfterHeader for SyntaxNode<'_> {
    /// Whether the token before this node is the `)` of a statement header.
    fn prev_token_is_close_paren(self) -> bool {
        let first = self.token_ids().start;
        first > 0 && self.tree().token(TokenId(first - 1)).kind() == R_PAREN
    }
}
