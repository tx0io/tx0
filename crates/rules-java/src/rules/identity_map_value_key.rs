use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, DECLARATOR, TYPE_ARGS};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::news_of;
use crate::scope::{Scopes, type_child};
use crate::syntax::recovered;
use crate::types::{STRING, Type, declared_type};

/// An `IdentityHashMap` finds a key only by the very same object. Boxed numbers and
/// strings are values: `map.get(1000)` boxes a new `Integer` that is not the one put in,
/// so lookups fail except for the small values the box caches. The
/// `IdentityHashMap` documentation warns that it breaks the `Map` contract on purpose.
///
/// Reported is the creation of an `IdentityHashMap` whose key type, written in its type
/// arguments or in the declared type of the variable it initializes, is a box of a
/// primitive or `String`.
pub(crate) struct IdentityMapValueKey(RuleInfo);

impl IdentityMapValueKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "identity-map-value-key",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an IdentityHashMap is keyed by boxed numbers or strings, which are equal without being the same object",
        ))
    }
}

impl Default for IdentityMapValueKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdentityMapValueKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR]).tokens(&["IdentityHashMap"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in news_of(cx, &["IdentityHashMap"]) {
            let Some(ty) = new.child(CLASS_TYPE) else { continue };
            let key = first_type_arg(ty).or_else(|| {
                let declarator = new.parent().filter(|p| p.kind() == DECLARATOR)?;
                first_type_arg(type_child(declarator.parent()?)?)
            });
            let Some(key) = key else { continue };
            let Some(kind) = declared_type(&scopes, key) else { continue };
            if (kind.is_boxed() || kind == STRING) && !recovered(new) {
                found.push((new, kind));
            }
        }
        for (new, kind) in found {
            let name = match kind {
                Type::Class(q) => q.rsplit('.').next().unwrap_or(q),
                _ => "value",
            };
            cx.report(
                new,
                format!("keys of type `{name}` are compared by identity here, so equal keys are not found"),
            )
            .emit();
        }
    }
}

/// The first type argument of a class type, if it has any.
fn first_type_arg(ty: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if ty.kind() != CLASS_TYPE {
        return None;
    }
    ty.child(TYPE_ARGS)?.first_child()
}
