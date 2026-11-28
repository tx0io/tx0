use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ELSE_KW, IF_STMT};

use super::{info, shape};

/// A chain of `if` and `else if` that ends without an `else` does nothing when no condition
/// holds, and a reader cannot tell whether that case was considered. A final `else`, even
/// one that only throws or holds a comment, says so.
///
/// The last `if` of a chain with at least one `else if` is reported. A plain `if` without
/// `else` is not a chain and is left alone.
pub(crate) struct ElseIfWithoutElse(RuleInfo);

impl ElseIfWithoutElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-if-without-else",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an if-else-if chain has no final else",
        ))
    }
}

impl Default for ElseIfWithoutElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseIfWithoutElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(IF_STMT) {
            let in_chain = statement.parent().is_some_and(|p| {
                p.kind() == IF_STMT
                    && p.child_token(ELSE_KW).is_some()
                    && p.children().nth(2) == Some(statement)
            });
            if !in_chain || statement.child_token(ELSE_KW).is_some() {
                continue;
            }
            let Some(keyword) = statement.first_token() else { continue };
            cx.report_span(
                shape::span_of(keyword),
                crate::symbol(statement),
                "this if-else-if chain ends without `else`",
            )
            .emit();
        }
    }
}
