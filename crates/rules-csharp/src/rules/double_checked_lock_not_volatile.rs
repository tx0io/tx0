use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, FIELD_DECL, IF_STMT, LOCK_STMT, NAME, VAR_DECLARATOR, VOLATILE_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{enclosing_type, has_modifier, is_null, members, operation, same_tokens, unparen};

use super::info;

/// In `if (instance == null) { lock (gate) { if (instance == null) instance = new T(); } }`
/// the first test runs without the lock. Without `volatile`, the write of the reference may
/// become visible to another thread before the writes of the constructor, which then uses an
/// object whose fields are not yet set. `Lazy<T>` or `LazyInitializer` do this correctly. The
/// rule reports the assignment in that pattern to a field of the same type declared without
/// `volatile`. The memory model of the .NET runtime on current hardware makes the pattern
/// work without it in practice, which is why the rule is strict.
pub(crate) struct DoubleCheckedLockNotVolatile(RuleInfo);

impl DoubleCheckedLockNotVolatile {
    pub(crate) fn new() -> Self {
        Self(info(
            "double-checked-lock-not-volatile",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-609"],
            "a field is initialized with double-checked locking but is not `volatile`, so another thread can see it half built",
        ))
    }
}

impl Default for DoubleCheckedLockNotVolatile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleCheckedLockNotVolatile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["lock"]) {
            return;
        }
        for lock in cx.nodes_of(LOCK_STMT) {
            let Some(outer) = lock.ancestors().find(|a| a.kind() == IF_STMT) else { continue };
            let Some(outer_name) = null_tested(outer) else { continue };
            let inner = lock
                .descendants()
                .find(|n| n.kind() == IF_STMT && null_tested(*n).is_some_and(|n| same_tokens(n, outer_name)));
            let Some(inner) = inner else { continue };
            let assign = inner.descendants().find(|n| {
                n.kind() == ASSIGN_EXPR
                    && operation(*n).is_some_and(|o| o.operator == "=" && same_tokens(o.left, outer_name))
            });
            let Some(assign) = assign else { continue };
            let Some(ty) = enclosing_type(lock) else { continue };
            let name = outer_name.text();
            let field = members(ty).filter(|m| m.kind() == FIELD_DECL).find(|f| {
                f.children()
                    .filter(|d| d.kind() == VAR_DECLARATOR)
                    .any(|d| d.child(NAME).is_some_and(|n| n.text() == name))
            });
            let Some(field) = field else { continue };
            if has_modifier(field, VOLATILE_KW) {
                continue;
            }
            let shown = String::from_utf8_lossy(name).into_owned();
            cx.report(
                assign,
                format!("`{shown}` is published by double-checked locking but is not `volatile`"),
            )
            .emit();
        }
    }
}

/// The plain name tested for null in the condition of an `if`.
fn null_tested(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let op = operation(unparen(stmt.first_child()?))?;
    if op.operator != "==" {
        return None;
    }
    let name = if is_null(op.right) {
        op.left
    } else if is_null(op.left) {
        op.right
    } else {
        return None;
    };
    (name.kind() == tx0_csharp::kind::NAME_REF).then_some(name)
}
