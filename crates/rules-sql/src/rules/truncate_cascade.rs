use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{DROP_STMT, TRUNCATE_STMT};
use tx0_syntax::SyntaxNode;

use super::info;

/// `TRUNCATE ... CASCADE` empties every table that references the truncated one, and
/// `DROP ... CASCADE` drops every object that depends on the dropped one, with no list of
/// what went. Naming the objects keeps the effect visible.
pub(crate) struct TruncateCascade(RuleInfo);

impl TruncateCascade {
    pub(crate) fn new() -> Self {
        Self(info(
            "cascade-removal",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`TRUNCATE` or `DROP` with `CASCADE` also removes dependent tables or objects",
        ))
    }
}

impl Default for TruncateCascade {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TruncateCascade {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let statements: Vec<SyntaxNode<'_>> =
            cx.nodes_of(TRUNCATE_STMT).chain(cx.nodes_of(DROP_STMT)).collect();
        for statement in statements {
            if statement.child_tokens().any(|t| t.text().eq_ignore_ascii_case(b"cascade")) {
                let what = if statement.kind() == TRUNCATE_STMT {
                    "empties every table referencing this one"
                } else {
                    "drops every object depending on this one"
                };
                super::report(cx, statement, format!("`CASCADE` {what}")).emit();
            }
        }
    }
}
