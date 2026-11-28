use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, RETURN_STMT, STARRED_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::defs::own_nodes;

use super::info;

/// Callers unpack a returned tuple into a fixed number of names; when one `return` gives two
/// items and another three, `a, b = f()` raises `ValueError` on some paths only. Checked are
/// `return` statements whose value is a tuple display without `*`; empty tuples are left alone.
pub(crate) struct ReturnedTupleLengthsDiffer(RuleInfo);

impl ReturnedTupleLengthsDiffer {
    pub(crate) fn new() -> Self {
        Self(info(
            "returned-tuple-lengths-differ",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a function returns tuples of different lengths on different paths, so unpacking its result fails on some of them",
        ))
    }
}

impl Default for ReturnedTupleLengthsDiffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnedTupleLengthsDiffer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            let mut lengths: Vec<(usize, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
            for stmt in own_nodes(def).filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child() else { continue };
                if value.kind() != TUPLE_EXPR
                    || value.first_child().is_none()
                    || value.children().any(|c| c.kind() == STARRED_EXPR)
                {
                    continue;
                }
                lengths.push((value.children().count(), value));
            }
            let Some(&(first, _)) = lengths.first() else { continue };
            if let Some(&(other, node)) = lengths.iter().find(|(n, _)| *n != first) {
                cx.report(node, format!("this returns {other} items where another `return` gives {first}"))
                    .emit();
            }
        }
    }
}
