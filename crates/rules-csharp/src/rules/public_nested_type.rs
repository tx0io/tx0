use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, INTERFACE_DECL, NAME, PUBLIC_KW, RECORD_DECL, STATIC_KW, STRUCT_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_type, has_modifier, name_text};

use super::info;

/// Callers have to name a nested type through its outer type, `Outer.Inner`, and most
/// navigation tools hide it. Nested types suit implementation details that are private to
/// the outer type; public ones read better at namespace level. Enums and types nested in
/// static classes are left alone.
pub(crate) struct PublicNestedType(RuleInfo);

impl PublicNestedType {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-nested-type",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public type is declared inside another public type",
        ))
    }
}

impl Default for PublicNestedType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicNestedType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, STRUCT_DECL, INTERFACE_DECL, RECORD_DECL] {
            for ty in cx.nodes_of(kind) {
                if !has_modifier(ty, PUBLIC_KW) {
                    continue;
                }
                let Some(outer) = ty
                    .parent()
                    .and_then(tx0_syntax::SyntaxNode::parent)
                    .filter(|o| [CLASS_DECL, STRUCT_DECL, RECORD_DECL, INTERFACE_DECL].contains(&o.kind()))
                else {
                    continue;
                };
                if !has_modifier(outer, PUBLIC_KW)
                    || has_modifier(outer, STATIC_KW)
                    || enclosing_type(outer).is_some()
                {
                    continue;
                }
                let name = name_text(ty);
                let outer_name = name_text(outer);
                cx.report(
                    ty.child(NAME).unwrap_or(ty),
                    format!("`{name}` is public and nested in `{outer_name}`"),
                )
                .emit();
            }
        }
    }
}
