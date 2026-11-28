use tx0_c::kind::{BINARY_EXPR, EQ2, EXTERN_KW, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::{DeclKind, Scopes};
use crate::types::decl_type;

/// `char name[32]; if (name == NULL)`: an array is not a pointer that can be null; it
/// converts to the address of its first element, which is never null, so the comparison
/// has a fixed result. Usually the test meant the first character, `name[0] == '\0'`.
///
/// The array must be declared in the file other than as a parameter, and not `extern`.
pub(crate) struct ArrayComparedWithNull(RuleInfo);

impl ArrayComparedWithNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-compared-with-null",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an array is compared with a null pointer, which its address never is",
        ))
    }
}

impl Default for ArrayComparedWithNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayComparedWithNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(BINARY_EXPR).collect();
        for expr in found {
            let Some(op) = crate::syntax::operation(expr) else { continue };
            if op.op() != EQ2 && op.op() != NEQ {
                continue;
            }
            let (array, other) = if super::null_tested(&scopes, expr, true).is_some()
                || super::null_tested(&scopes, expr, false).is_some()
            {
                if crate::syntax::unparen(op.left).kind() == tx0_c::kind::NAME_REF {
                    (op.left, op.right)
                } else {
                    (op.right, op.left)
                }
            } else {
                continue;
            };
            let _ = other;
            let Some(decl) = scopes.decl_of(array) else { continue };
            if !matches!(decl.kind, DeclKind::Local | DeclKind::StaticLocal | DeclKind::Global)
                || decl.specifiers.is_some_and(|s| s.child_token(EXTERN_KW).is_some())
                || !decl_type(&scopes, &decl).is_some_and(|t| t.is_array())
                || !as_written(&scopes, expr)
            {
                continue;
            }
            let name = crate::facts::name_of(decl.name);
            cx.report(expr, format!("`{name}` is an array, whose address is never null")).emit();
        }
    }
}
