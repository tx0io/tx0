use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ASSIGN_EXPR, CONSTRUCTOR_DECL, FIELD_DECL, LOCK_STMT, MEMBER_ACCESS, NAME, NAME_REF, READONLY_KW,
    THIS_EXPR, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{enclosing_type, has_modifier, members, operation, unparen};

use super::info;

/// Two threads exclude each other only when they lock the same object. If the locked field can
/// be reassigned, a thread that reads it after the change locks the new object while another
/// still holds the old one, and both run the protected code at once. The rule reports `lock`
/// on a field declared in the same type without `readonly` and assigned outside its
/// declaration and the constructors.
pub(crate) struct LockOnMutableField(RuleInfo);

impl LockOnMutableField {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-on-mutable-field",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `lock` takes a field that is assigned again outside the constructors, so threads may lock different objects",
        ))
    }
}

impl Default for LockOnMutableField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LockOnMutableField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["lock"]) {
            return;
        }
        for stmt in cx.nodes_of(LOCK_STMT) {
            let Some(target) = stmt.first_child().map(unparen) else { continue };
            let name = match target.kind() {
                k if k == NAME_REF => target.text(),
                k if k == MEMBER_ACCESS && target.first_child().is_some_and(|c| c.kind() == THIS_EXPR) => {
                    target.child_tokens().last().map_or(&b""[..], |t| t.text())
                }
                _ => continue,
            };
            let Some(ty) = enclosing_type(stmt) else { continue };
            let Some(field) = field_named(ty, name) else { continue };
            if has_modifier(field, READONLY_KW) {
                continue;
            }
            let Some(reassigned) = reassignment(ty, name) else { continue };
            let shown = String::from_utf8_lossy(name).into_owned();
            cx.report(
                target,
                format!("`{shown}` is assigned again elsewhere, so the locked object can change"),
            )
            .label(reassigned, "assigned here")
            .emit();
        }
    }
}

/// An assignment to the field outside constructors.
fn reassignment<'a>(ty: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    ty.descendants().filter(|n| n.kind() == ASSIGN_EXPR).find(|a| {
        operation(*a).is_some_and(|op| {
            let left = op.left;
            let named = (left.kind() == NAME_REF && left.text() == name)
                || (left.kind() == MEMBER_ACCESS
                    && left.first_child().is_some_and(|c| c.kind() == THIS_EXPR)
                    && left.child_tokens().last().is_some_and(|t| t.text() == name));
            named && !a.ancestors().any(|c| c.kind() == CONSTRUCTOR_DECL)
        })
    })
}

fn field_named<'a>(ty: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    members(ty).filter(|m| m.kind() == FIELD_DECL).find(|f| {
        f.children()
            .filter(|d| d.kind() == VAR_DECLARATOR)
            .any(|d| d.child(NAME).is_some_and(|n| n.text() == name))
    })
}
