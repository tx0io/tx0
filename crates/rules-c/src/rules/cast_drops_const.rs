use tx0_c::kind::{CAST_EXPR, CONST_KW, POINTER_DECLARATOR, SPECIFIERS, STAR, TYPE_NAME, VOID_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::text;
use super::{as_written, info};
use crate::scope::Scopes;
use crate::types::{Derived, derivations};

/// `char *s = (char *)name;` with `const char *name`: the cast removes `const` from what
/// the pointer points to, so a write through the result compiles, and is undefined if the
/// object really is constant, as a string literal is.
///
/// The operand must be a variable declared in the file as a pointer to a `const` type,
/// and the cast to a pointer to the same kind of type without `const`. Casts to `void *`
/// are left alone, since they mostly pass the pointer on to functions such as `free`.
pub(crate) struct CastDropsConst(RuleInfo);

impl CastDropsConst {
    pub(crate) fn new() -> Self {
        Self(info(
            "cast-drops-const",
            Tier::Strict,
            Level::Warning,
            &["smell", "cwe-704"],
            "a cast turns a pointer to `const` data into a pointer through which the data can be written",
        ))
    }
}

impl Default for CastDropsConst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CastDropsConst {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CAST_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for cast in cx.nodes_of(CAST_EXPR) {
            let mut children = cast.children();
            let (Some(target), Some(operand)) = (children.next(), children.next()) else { continue };
            if target.kind() != TYPE_NAME {
                continue;
            }
            let mut parts = target.children();
            let (Some(specifiers), Some(declarator), None) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let single_pointer = declarator.kind() == POINTER_DECLARATOR
                && declarator.children().next().is_none()
                && declarator.child_tokens().filter(|t| t.kind() == STAR).count() == 1;
            if specifiers.kind() != SPECIFIERS || !single_pointer {
                continue;
            }
            if specifiers.child_tokens().any(|t| t.kind() == CONST_KW || t.kind() == VOID_KW) {
                continue;
            }
            let Some(decl) = scopes.decl_of(operand) else { continue };
            let constant_pointee = decl.certain()
                && decl.specifiers.is_some_and(|s| s.child_tokens().any(|t| t.kind() == CONST_KW))
                && decl
                    .declarator
                    .and_then(derivations)
                    .is_some_and(|d| matches!(d.as_slice(), [Derived::Pointer { .. }]));
            if !constant_pointee || !as_written(&scopes, cast) {
                continue;
            }
            cx.report(cast, format!("this cast drops the `const` of what `{}` points to", text(decl.name)))
                .note("a write through the result is undefined if the data is really constant")
                .emit();
        }
    }
}
