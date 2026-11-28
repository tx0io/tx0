use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{GROUP_BY_CLAUSE, NAME_REF, QUERY_SPEC, SELECT_ITEM, SELECT_LIST};

use super::info;
use crate::syntax::{has_error, parts, same_code};

/// `SELECT dept, name, COUNT(*) ... GROUP BY dept`: `name` is neither grouped nor
/// aggregated, so each group has many values for it. PostgreSQL accepts it only when the
/// grouped columns include the table's key, SQL Server and Oracle reject it, and MySQL and
/// SQLite pick a value from an arbitrary row.
pub(crate) struct GroupByNonaggregated(RuleInfo);

impl GroupByNonaggregated {
    pub(crate) fn new() -> Self {
        Self(info(
            "group-by-nonaggregated",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a selected column is neither grouped nor aggregated in a grouped query",
        ))
    }
}

impl Default for GroupByNonaggregated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GroupByNonaggregated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // MySQL and SQLite accept it and pick a value, which is often meant there.
        if matches!(
            crate::syntax::dialect(cx.tree().root()),
            tx0_sql::Dialect::MySql | tx0_sql::Dialect::Sqlite
        ) {
            return;
        }
        for spec in cx.nodes_of(QUERY_SPEC) {
            let (Some(group), Some(list)) = (spec.child(GROUP_BY_CLAUSE), spec.child(SELECT_LIST)) else {
                continue;
            };
            if has_error(spec) {
                continue;
            }
            let keys: Vec<_> = group.children().collect();
            if keys.iter().any(|k| k.kind() != NAME_REF) {
                // Rollups, expressions and grouping sets are left alone.
                continue;
            }
            let key_names: Vec<String> = keys.iter().filter_map(|k| parts(*k).pop()).collect();
            if key_names.iter().any(|k| k == "id") {
                // Grouping by a key makes the other columns of its table depend on it.
                continue;
            }
            for item in list.children().filter(|i| i.kind() == SELECT_ITEM) {
                let Some(expr) = item.first_child().filter(|e| e.kind() == NAME_REF) else { continue };
                let (key_parts, expr_parts) =
                    (keys.iter().map(|k| parts(*k)).collect::<Vec<_>>(), parts(expr));
                let grouped = keys.iter().any(|k| same_code(*k, expr))
                    || key_parts.iter().any(|k| {
                        k.last() == expr_parts.last()
                            && (k.len() == 1 || expr_parts.len() == 1 || *k == expr_parts)
                    });
                if grouped {
                    continue;
                }
                let alias_grouped = item
                    .child(tx0_sql::kind::ALIAS)
                    .and_then(crate::scope::alias_name)
                    .is_some_and(|a| key_names.contains(&a));
                if alias_grouped {
                    continue;
                }
                let text = String::from_utf8_lossy(expr.text()).into_owned();
                super::report(cx, expr, format!("`{text}` is neither grouped nor aggregated")).emit();
            }
        }
    }
}
