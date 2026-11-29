use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    CREATE_TRIGGER_STMT, CTE, FROM_CLAUSE, NAME_REF, QUERY_SPEC, SELECT_LIST, WHERE_CLAUSE, WITH_CLAUSE,
};
use tx0_syntax::SyntaxNode;
use tx0_syntax::shape::descendants_within;

use super::info;
use crate::scope::tables;
use crate::syntax::{in_procedural_code, is_name_token, normalize, parts};

/// `SELECT o.id FROM orders ord`: a column is qualified with a name that is neither an
/// alias nor a table of the query or of a query around it, which the database rejects.
/// Code in routines and triggers, where the qualifier may be a record or a package, is
/// left alone.
pub(crate) struct UnknownTableReference(RuleInfo);

impl UnknownTableReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-table-reference",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a column is qualified with a name that is not a table or alias of the query",
        ))
    }
}

impl Default for UnknownTableReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnknownTableReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(QUERY_SPEC) {
            if in_procedural_code(spec)
                || spec.ancestors().any(|a| a.kind() == CREATE_TRIGGER_STMT)
                || crate::syntax::has_error(spec)
            {
                continue;
            }
            if spec.child(FROM_CLAUSE).is_none() {
                continue;
            }
            let known = visible(spec);
            if known.is_empty() {
                continue;
            }
            let parts_of_spec = [spec.child(SELECT_LIST), spec.child(WHERE_CLAUSE)];
            for part in parts_of_spec.into_iter().flatten() {
                // Names of a subquery belong to it: the walk does not enter one.
                for name in
                    descendants_within(part, |n| n.kind() != QUERY_SPEC).filter(|n| n.kind() == NAME_REF)
                {
                    if name.parent().is_some_and(|p| {
                        p.kind() == tx0_sql::kind::CALL_EXPR && p.first_child() == Some(name)
                    }) {
                        continue;
                    }
                    let p = parts(name);
                    if p.len() != 2 {
                        continue;
                    }
                    let qualifier = &p[0];
                    if !known.contains(qualifier) {
                        super::report(
                            cx,
                            name,
                            format!("`{qualifier}` is not a table or alias of this query"),
                        )
                        .emit();
                    }
                }
            }
        }
    }
}

/// The names a query can qualify columns with: its own tables and aliases, those of the
/// queries around it, and common table expressions.
fn visible(spec: SyntaxNode<'_>) -> Vec<String> {
    let mut out = Vec::new();
    // Every table named anywhere in the statement counts, also the targets of `UPDATE`,
    // `DELETE` and `MERGE` around a subquery.
    let statement = spec
        .ancestors()
        .find(|a| {
            a.parent().is_some_and(|p| {
                p.kind() == tx0_sql::kind::SOURCE_FILE || p.kind() == tx0_sql::kind::STMT_LIST
            })
        })
        .unwrap_or(spec);
    for table in statement
        .descendants()
        .filter(|d| d.kind() == tx0_sql::kind::TABLE_REF || d.kind() == tx0_sql::kind::DERIVED_TABLE)
    {
        if let Some(t) = crate::scope::table_of(table) {
            out.extend(t.alias.clone());
            out.extend(t.name.clone());
        }
    }
    for query in std::iter::once(spec).chain(spec.ancestors().filter(|a| a.kind() == QUERY_SPEC)) {
        let Some(from) = query.child(FROM_CLAUSE) else { continue };
        for table in tables(from) {
            out.extend(table.alias.clone());
            out.extend(table.name.clone());
            if let Some(name) = table.node.child(tx0_sql::kind::OBJECT_NAME) {
                out.extend(parts(name));
            }
            if table.node.descendants().any(|d| d.kind() == tx0_sql::kind::CALL_EXPR) && table.alias.is_none()
            {
                // A table function without an alias is referred to by its name.
                out.push(String::new());
            }
        }
    }
    for with in
        spec.ancestors().flat_map(|a| a.children().filter(|c| c.kind() == WITH_CLAUSE).collect::<Vec<_>>())
    {
        for cte in with.children().filter(|c| c.kind() == CTE) {
            out.extend(cte.first_token().filter(|t| is_name_token(*t)).map(|t| normalize(t.text())));
        }
    }
    // Pseudo tables of triggers and of `OUTPUT` clauses, and `EXCLUDED` of upserts.
    out.extend(["inserted", "deleted", "new", "old", "excluded"].map(str::to_owned));
    out
}
