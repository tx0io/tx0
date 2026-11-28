use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{FROM_CLAUSE, NAME_REF, QUERY_SPEC, SELECT_LIST, SUBQUERY, WHERE_CLAUSE};

use super::info;
use crate::scope::{Catalog, tables};
use crate::syntax::parts;

/// `SELECT id FROM orders JOIN customers ON ...` where both tables, as the file creates
/// them, have a column `id`: the database cannot tell which is meant and rejects the query.
pub(crate) struct AmbiguousColumn(RuleInfo);

impl AmbiguousColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "ambiguous-column",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "an unqualified column exists in more than one table of the query",
        ))
    }
}

impl Default for AmbiguousColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AmbiguousColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let catalog = cx.shared(Catalog::new);
        if catalog.tables.is_empty() {
            return;
        }
        for spec in cx.nodes_of(QUERY_SPEC) {
            let Some(from) = spec.child(FROM_CLAUSE) else { continue };
            let found = tables(from);
            if found.len() < 2 {
                continue;
            }
            let Some(definitions): Option<Vec<_>> =
                found.iter().map(|t| t.name.as_deref().and_then(|n| catalog.table(n))).collect()
            else {
                continue;
            };
            for part in [spec.child(SELECT_LIST), spec.child(WHERE_CLAUSE)].into_iter().flatten() {
                for name in part.descendants().filter(|n| n.kind() == NAME_REF) {
                    if name.ancestors().take_while(|a| *a != part).any(|a| a.kind() == SUBQUERY) {
                        continue;
                    }
                    let p = parts(name);
                    let [column] = p.as_slice() else { continue };
                    let owners = definitions.iter().filter(|d| d.column(column).is_some()).count();
                    if owners > 1 {
                        super::report(
                            cx,
                            name,
                            format!("`{column}` exists in {owners} tables of this query; qualify it"),
                        )
                        .emit();
                    }
                }
            }
        }
    }
}
