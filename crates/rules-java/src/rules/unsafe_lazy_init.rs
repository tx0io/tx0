use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, IF_STMT, LITERAL, NULL_KW, SYNCHRONIZED_STMT, VOLATILE_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, VarKind, Variable};
use crate::syntax::{operation, unparen};

/// `if (instance == null) { synchronized (lock) { if (instance == null) { instance = new
/// Service(); } } }` on a field that is not `volatile` can hand a half-built object to
/// another thread: without `volatile`, the write of the reference may become visible
/// before the writes made by the constructor, and the first check, made without the lock,
/// sees it.
///
/// Reported when both checks compare the same field of this file with `null`, the inner
/// one assigns it, and the field is not `volatile`.
pub(crate) struct UnsafeLazyInit(RuleInfo);

impl UnsafeLazyInit {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-lazy-init",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a field is initialized lazily with a check outside the lock, but is not `volatile`",
        ))
    }
}

impl Default for UnsafeLazyInit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsafeLazyInit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for outer in cx.nodes_of(IF_STMT) {
            let Some(field) = null_checked(&scopes, outer) else { continue };
            if field.has_modifier(VOLATILE_KW) {
                continue;
            }
            let Some(then) = outer.children().nth(1) else { continue };
            let sync = std::iter::once(then).chain(then.children()).find(|n| n.kind() == SYNCHRONIZED_STMT);
            let Some(sync) = sync else { continue };
            let inner =
                sync.descendants().find(|n| n.kind() == IF_STMT && null_checked(&scopes, *n) == Some(field));
            let Some(inner) = inner else { continue };
            let assigns = inner.descendants().any(|n| {
                n.kind() == ASSIGN_EXPR
                    && operation(n)
                        .is_some_and(|op| op.operator == "=" && scopes.variable_of(op.left) == Some(field))
            });
            if !assigns {
                continue;
            }
            let name = String::from_utf8_lossy(field.name.text()).into_owned();
            cx.report(outer.first_child().unwrap_or(outer), format!("`{name}` is checked outside the lock but is not `volatile`"))
                .label(field.node, "declared here")
                .note("another thread can see the reference before the object is fully built; declare the field `volatile`")
                .emit();
        }
    }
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
