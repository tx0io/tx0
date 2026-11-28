use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CTE, WITH_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{is_name_token, normalize};

/// A common table expression that no part of the statement reads: its query never runs, or
/// runs for nothing in databases that materialize it.
pub(crate) struct UnusedCte(RuleInfo);

impl UnusedCte {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-cte",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a common table expression is defined but never used",
        ))
    }
}

impl Default for UnusedCte {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedCte {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for with in cx.nodes_of(WITH_CLAUSE) {
            let Some(statement) = with.parent() else { continue };
            let ctes: Vec<SyntaxNode<'_>> = with.children().filter(|c| c.kind() == CTE).collect();
            for cte in &ctes {
                let Some(name_token) = cte.first_token().filter(|t| is_name_token(*t)) else { continue };
                let name = normalize(name_token.text());
                let used = statement
                    .tokens()
                    .any(|t| t.id() != name_token.id() && is_name_token(t) && normalize(t.text()) == name);
                if !used {
                    super::report(cx, *cte, format!("`{name}` is never used")).emit();
                }
            }
        }
    }
}
