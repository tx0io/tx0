use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ASSIGN_STMT, ASSIGNMENT, NAME_REF, ON_CONFLICT_CLAUSE, VARIABLE_REF};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_error, same_code, unparen};

/// `x := x`, `SET @n = @n`, `UPDATE t SET a = a`: a column or variable is assigned its own
/// value, which changes nothing. Usually the right side was meant to be another name.
///
/// MySQL's `ON DUPLICATE KEY UPDATE id = id`, the way to ignore a duplicate, is left alone.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a column or variable is assigned its own value",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let nodes: Vec<SyntaxNode<'_>> = cx.nodes_of(ASSIGNMENT).chain(cx.nodes_of(ASSIGN_STMT)).collect();
        for node in nodes {
            if node.ancestors().any(|a| a.kind() == ON_CONFLICT_CLAUSE) || has_error(node) {
                continue;
            }
            let mut children = node.children();
            let (Some(target), Some(value)) = (children.next(), children.next()) else { continue };
            let value = unparen(value);
            let plain = |n: SyntaxNode<'_>| n.kind() == NAME_REF || n.kind() == VARIABLE_REF;
            if !plain(target) || !plain(value) || !same_code(target, value) {
                continue;
            }
            let name = String::from_utf8_lossy(target.text()).into_owned();
            super::report(cx, node, format!("`{name}` is assigned its own value")).emit();
        }
    }
}
