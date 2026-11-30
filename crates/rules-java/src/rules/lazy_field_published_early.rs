use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ARRAY_ACCESS, ASSIGN_EXPR, BLOCK, EXPR_STMT, FIELD_ACCESS, IF_STMT, LITERAL, METHOD_CALL, NULL_KW,
    SYNCHRONIZED_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, VarKind, Variable};
use crate::syntax::{Call, operation, unparen};

/// In double-checked locking, `if (cache == null) { synchronized (lock) { if (cache == null)
/// { cache = new Cache(); cache.load(); } } }` stores the object in the field before it is
/// set up. Another thread makes the first check without the lock, sees a field that is no
/// longer `null`, and goes on to use an object whose `load()` has not run yet, or is still
/// running. `volatile` does not help here: it orders the writes made before the assignment,
/// not the ones after it.
///
/// Reported, inside the inner check of double-checked locking on a field of this file, is
/// an assignment of the field that is followed, in the same block, by a statement that calls
/// a method on the object in the field or assigns one of its fields or elements. Building the object in a local variable and assigning the field as the
/// last step publishes it complete.
pub(crate) struct LazyFieldPublishedEarly(RuleInfo);

impl LazyFieldPublishedEarly {
    pub(crate) fn new() -> Self {
        Self(info(
            "lazy-field-published-early",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a lazily created field is assigned before its setup ends, so a thread that checks it without the lock may use it unfinished",
        ))
    }
}

impl Default for LazyFieldPublishedEarly {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LazyFieldPublishedEarly {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SYNCHRONIZED_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for outer in cx.nodes_of(IF_STMT) {
            let Some(field) = null_checked(&scopes, outer) else { continue };
            let Some(then) = outer.children().nth(1) else { continue };
            let Some(sync) =
                std::iter::once(then).chain(then.children()).find(|n| n.kind() == SYNCHRONIZED_STMT)
            else {
                continue;
            };
            let Some(inner) = sync
                .children()
                .filter(|n| n.kind() == BLOCK)
                .flat_map(SyntaxNode::children)
                .find(|n| n.kind() == IF_STMT && null_checked(&scopes, *n) == Some(field))
            else {
                continue;
            };
            let Some(block) = inner.children().nth(1).filter(|b| b.kind() == BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            let Some(at) = statements.iter().position(|s| assigns(&scopes, *s, field)) else { continue };
            let Some(later) = statements[at + 1..].iter().find(|s| uses(&scopes, **s, field)) else {
                continue;
            };
            found.push((statements[at], *later, field));
        }
        for (assignment, later, field) in found {
            let name = String::from_utf8_lossy(field.name.text()).into_owned();
            cx.report(assignment, format!("`{name}` is published here, before its setup below is done"))
                .label(later, "still setting it up")
                .note("a thread that sees the field set skips the lock; build the object in a local variable and assign the field last")
                .emit();
        }
    }
}

/// Whether a statement is a plain assignment of the field.
fn assigns(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>, field: Variable<'_>) -> bool {
    stmt.kind() == EXPR_STMT
        && stmt.first_child().is_some_and(|e| {
            e.kind() == ASSIGN_EXPR
                && operation(e)
                    .is_some_and(|op| op.operator == "=" && scopes.variable_of(op.left) == Some(field))
        })
}

/// Whether a statement goes on setting up the object in the field: it calls a method on it,
/// or assigns one of its fields or elements.
fn uses(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>, field: Variable<'_>) -> bool {
    let is_field =
        |n: Option<SyntaxNode<'_>>| n.is_some_and(|n| scopes.variable_of(unparen(n)) == Some(field));
    stmt.descendants().any(|n| {
        if n.kind() == METHOD_CALL {
            return Call::of(n).is_some_and(|c| is_field(c.receiver));
        }
        if n.kind() == ASSIGN_EXPR {
            let target = n.first_child().map(unparen);
            return target.is_some_and(|t| {
                (t.kind() == FIELD_ACCESS || t.kind() == ARRAY_ACCESS) && is_field(t.first_child())
            });
        }
        false
    })
}

/// The field an `if` statement compares with `null` by `==`.
fn null_checked<'a>(scopes: &Scopes<'a>, stmt: SyntaxNode<'_>) -> Option<Variable<'a>> {
    let op = operation(unparen(stmt.first_child()?))?;
    if op.operator != "==" {
        return None;
    }
    let is_null = |n: SyntaxNode<'_>| {
        let n = unparen(n);
        n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == NULL_KW)
    };
    let other = if is_null(op.right) {
        op.left
    } else if is_null(op.left) {
        op.right
    } else {
        return None;
    };
    scopes.variable_of(other).filter(|v| v.kind == VarKind::Field)
}
