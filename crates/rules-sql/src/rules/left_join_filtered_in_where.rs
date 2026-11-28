use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    AND_KW, BETWEEN_EXPR, BINARY_EXPR, EQ, FROM_CLAUSE, GT, GT_EQ, IN_EXPR, JOIN_CONDITION, JOIN_EXPR,
    LEFT_KW, LIKE_EXPR, LT, LT_EQ, NAME_REF, NEQ, NOT_KW, PAREN_EXPR, QUERY_SPEC, USING_CLAUSE, WHERE_CLAUSE,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{table_of, tables};
use crate::syntax::{binary, is_constant, parts};

/// `FROM a LEFT JOIN b ON ... WHERE b.status = 'x'`: the condition on `b` is false for the
/// rows the outer join adds, where `b`'s columns are NULL, so it removes them, and the query
/// works as an inner join. A condition meant to filter `b` belongs in the `ON` clause; a
/// query meant to filter the result had better say `JOIN`.
///
/// Only conditions that are conjuncts of `WHERE` and compare a column of the joined table
/// with a constant count; `IS NULL` tests and conditions under `OR` are left alone.
pub(crate) struct LeftJoinFilteredInWhere(RuleInfo);

impl LeftJoinFilteredInWhere {
    pub(crate) fn new() -> Self {
        Self(info(
            "left-join-filtered-in-where",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `WHERE` condition on the table of a `LEFT JOIN` removes the rows the join adds",
        ))
    }
}

impl Default for LeftJoinFilteredInWhere {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LeftJoinFilteredInWhere {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(QUERY_SPEC) {
            let (Some(from), Some(clause)) = (spec.child(FROM_CLAUSE), spec.child(WHERE_CLAUSE)) else {
                continue;
            };
            let outer: Vec<String> = left_joined(from);
            if outer.is_empty() {
                continue;
            }
            let mut conjuncts = Vec::new();
            if let Some(condition) = clause.first_child() {
                split_and(condition, &mut conjuncts);
            }
            for condition in conjuncts {
                let Some(column) = compared_column(condition) else { continue };
                let names = parts(column);
                let [qualifier, _] = names.as_slice() else { continue };
                if outer.contains(qualifier) {
                    super::report(
                        cx,
                        condition,
                        format!("this condition on `{qualifier}` turns the `LEFT JOIN` into an inner join"),
                    )
                    .note("move it into the `ON` clause, or write `JOIN`")
                    .emit();
                }
            }
        }
    }
}

/// The names by which the query refers to tables on the right of a `LEFT JOIN`.
fn left_joined(from: SyntaxNode<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for join in from.descendants().filter(|n| n.kind() == JOIN_EXPR) {
        if join.ancestors().take_while(|a| *a != from).any(|a| a.kind() == QUERY_SPEC)
            || join.child_token(LEFT_KW).is_none()
        {
            continue;
        }
        let right = join.children().filter(|c| c.kind() != JOIN_CONDITION && c.kind() != USING_CLAUSE).last();
        let Some(right) = right else { continue };
        if right.kind() == JOIN_EXPR {
            out.extend(tables(right).iter().filter_map(|t| t.reference().map(str::to_owned)));
        } else if let Some(table) = table_of(right)
            && let Some(reference) = table.reference()
        {
            out.push(reference.to_owned());
        }
    }
    out
}

fn split_and<'a>(node: SyntaxNode<'a>, out: &mut Vec<SyntaxNode<'a>>) {
    if node.kind() == PAREN_EXPR {
        if let Some(inner) = node.first_child() {
            split_and(inner, out);
        }
        return;
    }
    if let Some(b) = binary(node)
        && b.op.kind() == AND_KW
    {
        split_and(b.left, out);
        split_and(b.right, out);
        return;
    }
    out.push(node);
}

/// The qualified column a condition compares with a constant, if it does.
fn compared_column(condition: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match condition.kind() {
        k if k == BINARY_EXPR => {
            let b = binary(condition)?;
            if ![EQ, NEQ, LT, GT, LT_EQ, GT_EQ].contains(&b.op.kind()) {
                return None;
            }
            if b.left.kind() == NAME_REF && is_constant(b.right) {
                Some(b.left)
            } else if b.right.kind() == NAME_REF && is_constant(b.left) {
                Some(b.right)
            } else {
                None
            }
        }
        k if k == IN_EXPR || k == LIKE_EXPR || k == BETWEEN_EXPR => {
            if condition.child_token(NOT_KW).is_some() {
                return None;
            }
            condition.first_child().filter(|c| c.kind() == NAME_REF)
        }
        _ => None,
    }
}
