use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{FROM_CLAUSE, JOIN_EXPR, NAME_REF, QUERY_SPEC, SELECT_LIST, SUBQUERY, WHERE_CLAUSE};

use super::info;

/// In a query over several tables, a column without its table's alias makes the reader
/// look up which table has it, and breaks when another table gains a column of the same
/// name.
pub(crate) struct UnqualifiedColumnInJoin(RuleInfo);

impl UnqualifiedColumnInJoin {
    pub(crate) fn new() -> Self {
        Self(info(
            "unqualified-column-in-join",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a query over several tables names a column without its table",
        ))
    }
}

impl Default for UnqualifiedColumnInJoin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnqualifiedColumnInJoin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(QUERY_SPEC) {
            let Some(from) = spec.child(FROM_CLAUSE) else { continue };
            if from.children().all(|c| c.kind() != JOIN_EXPR) {
                continue;
            }
            let parts = [spec.child(SELECT_LIST), spec.child(WHERE_CLAUSE)];
            for part in parts.into_iter().flatten() {
                let first = part.descendants().find(|n| {
                    n.kind() == NAME_REF
                        && n.child_tokens().count() == 1
                        && n.parent().is_some_and(|p| p.kind() != tx0_sql::kind::CALL_EXPR)
                        && n.ancestors().take_while(|a| *a != part).all(|a| a.kind() != SUBQUERY)
                });
                if let Some(name) = first {
                    let text = String::from_utf8_lossy(name.text()).into_owned();
                    super::report(cx, name, format!("`{text}` does not say which table it comes from"))
                        .emit();
                }
            }
        }
    }
}
