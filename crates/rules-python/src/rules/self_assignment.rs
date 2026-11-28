use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, BLOCK, ELIF_CLAUSE, ELSE_CLAUSE, IF_STMT, NAME, STARRED_EXPR, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{ScopeKind, Scopes};
use crate::syntax::{same_tokens, unparen};

/// `x = x` in a function: assigning a local variable to itself does nothing, and usually
/// stands for an assignment to something else, such as an attribute of the same name.
///
/// Only names in functions are checked. In a class body `name = name` copies a global into
/// the class, and at the top of a module it marks an import as used. `self.x = self.x` can
/// run a property setter or turn a class attribute into an instance attribute, and
/// `a[i] = a[i]` calls `__setitem__`. An assignment that makes up a whole branch of an `if`
/// statement, as in `else: x = x`, says on purpose that the value stays.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assignment stores a name's value back into the same name",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let mut parts = stmt.children();
            let (Some(target), Some(value), None) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            let (target, value) = (unparen(target), unparen(value));
            // Outside a tuple, the target itself must be a name with the value's tokens.
            if target.kind() != TUPLE_EXPR && !(target.kind() == NAME && same_tokens(target, value)) {
                continue;
            }
            let pairs: Vec<(SyntaxNode<'_>, SyntaxNode<'_>)> = if target.kind() == TUPLE_EXPR {
                let (left, right): (Vec<_>, Vec<_>) =
                    (target.children().collect(), value.children().collect());
                let starred = left.iter().chain(&right).any(|n| n.kind() == STARRED_EXPR);
                if value.kind() != TUPLE_EXPR || left.len() != right.len() || starred {
                    continue;
                }
                left.into_iter().zip(right).collect()
            } else {
                vec![(target, value)]
            };
            let candidates: Vec<SyntaxNode<'_>> = pairs
                .into_iter()
                .map(|(l, r)| (unparen(l), unparen(r)))
                .filter(|(l, r)| l.kind() == NAME && same_tokens(*l, *r))
                .map(|(l, _)| l)
                .collect();
            if candidates.is_empty() || whole_branch(stmt) {
                continue;
            }
            let scope = scopes.get_or_insert_with(|| Scopes::of(cx)).scope_of(stmt);
            if !matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda) {
                continue;
            }
            for name in candidates {
                let text = cx.text_of(name).to_owned();
                cx.report(name, format!("`{text}` is assigned to itself"))
                    .note("an assignment of a variable to itself has no effect")
                    .emit();
            }
        }
    }
}

/// Whether a statement is the only one in a branch of an `if` statement.
fn whole_branch(stmt: SyntaxNode<'_>) -> bool {
    let Some(block) = stmt.parent().filter(|b| b.kind() == BLOCK) else { return false };
    let branch = block.parent().is_some_and(|p| [IF_STMT, ELIF_CLAUSE, ELSE_CLAUSE].contains(&p.kind()));
    branch && block.children().count() == 1
}
