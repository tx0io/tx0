use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXISTS_EXPR, FROM_CLAUSE, NAME_REF, QUERY_SPEC, WHERE_CLAUSE};

use super::info;
use crate::scope::tables;
use crate::syntax::{is_name_token, normalize};

/// `SELECT ... FROM orders o WHERE EXISTS (SELECT 1 FROM payments p WHERE p.state = 'x')`:
/// the subquery does not mention the outer query, so its answer is the same for every
/// row, and the filter keeps all rows or none. Usually the correlation, such as
/// `p.order_id = o.id`, was forgotten.
pub(crate) struct UncorrelatedExists(RuleInfo);

impl UncorrelatedExists {
    pub(crate) fn new() -> Self {
        Self(info(
            "uncorrelated-exists",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an `EXISTS` filter of a query does not refer to the query, so it keeps all rows or none",
        ))
    }
}

impl Default for UncorrelatedExists {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncorrelatedExists {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for exists in cx.nodes_of(EXISTS_EXPR) {
            let Some(clause) = exists.ancestors().find(|a| a.kind() == WHERE_CLAUSE) else { continue };
            let Some(outer) = clause.parent().filter(|p| p.kind() == QUERY_SPEC) else { continue };
            let Some(from) = outer.child(FROM_CLAUSE) else { continue };
            let names: Vec<String> =
                tables(from).iter().flat_map(|t| t.alias.clone().into_iter().chain(t.name.clone())).collect();
            if names.is_empty() {
                continue;
            }
            let mentions = exists.descendants().filter(|n| n.kind() == NAME_REF).any(|n| {
                n.child_tokens().filter(|t| is_name_token(*t)).any(|t| names.contains(&normalize(t.text())))
            }) || exists.tokens().any(|t| t.kind() == tx0_sql::kind::VARIABLE);
            if !mentions {
                super::report(
                    cx,
                    exists,
                    "this `EXISTS` does not refer to the outer query and has the same answer for every row",
                )
                .emit();
            }
        }
    }
}
