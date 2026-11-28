use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CLASS_DECL, COMPILATION_UNIT, CONSTRUCTOR_DECL, ENUM_DECL, EVENT_FIELD_DECL, EXPLICIT_INTERFACE,
    FIELD_DECL, FILE_SCOPED_NAMESPACE_DECL, INTERFACE_DECL, INTERNAL_KW, METHOD_DECL, NAME, NAMESPACE_BODY,
    PRIVATE_KW, PROPERTY_DECL, PROTECTED_KW, PUBLIC_KW, RECORD_DECL, STATIC_KW, STRUCT_DECL, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{has_word_modifier, modifiers, name_text};

use super::info;

/// A member without an access modifier is `private`, and a top-level type is `internal`.
/// Writing the modifier makes the decision visible instead of leaving readers to recall the
/// default. Members of interfaces and enums, explicit interface implementations, static
/// constructors, finalizers and partial methods are left alone.
pub(crate) struct ImplicitAccessModifier(RuleInfo);

impl ImplicitAccessModifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-access-modifier",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a member or type is declared without an access modifier and gets the default one",
        ))
    }
}

impl Default for ImplicitAccessModifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImplicitAccessModifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let kinds = [
            METHOD_DECL,
            PROPERTY_DECL,
            FIELD_DECL,
            EVENT_FIELD_DECL,
            CONSTRUCTOR_DECL,
            CLASS_DECL,
            STRUCT_DECL,
            INTERFACE_DECL,
            RECORD_DECL,
            ENUM_DECL,
        ];
        for kind in kinds {
            for decl in cx.nodes_of(kind) {
                let Some(holder) = decl
                    .parent()
                    .and_then(|p| if p.kind() == tx0_csharp::kind::TYPE_BODY { p.parent() } else { Some(p) })
                else {
                    continue;
                };
                let top =
                    [COMPILATION_UNIT, NAMESPACE_BODY, FILE_SCOPED_NAMESPACE_DECL].contains(&holder.kind());
                if !top && ![CLASS_DECL, STRUCT_DECL, RECORD_DECL].contains(&holder.kind()) {
                    continue;
                }
                if explicit_access(decl)
                    || decl.child(EXPLICIT_INTERFACE).is_some()
                    || has_word_modifier(decl, "partial")
                {
                    continue;
                }
                if kind == CONSTRUCTOR_DECL && modifiers(decl).any(|t| t.kind() == STATIC_KW) {
                    continue;
                }
                let name = if kind == FIELD_DECL || kind == EVENT_FIELD_DECL {
                    decl.children().find(|c| c.kind() == VAR_DECLARATOR).map(name_text).unwrap_or_default()
                } else {
                    name_text(decl)
                };
                let default = if top { "internal" } else { "private" };
                let at = decl
                    .child(NAME)
                    .or_else(|| {
                        decl.children().find(|c| c.kind() == VAR_DECLARATOR).and_then(|d| d.child(NAME))
                    })
                    .unwrap_or(decl);
                cx.report(at, format!("`{name}` has no access modifier and is `{default}` by default"))
                    .emit();
            }
        }
    }
}

fn explicit_access(decl: SyntaxNode<'_>) -> bool {
    modifiers(decl).any(|t| {
        [PUBLIC_KW, PRIVATE_KW, PROTECTED_KW, INTERNAL_KW].contains(&t.kind()) || t.text() == b"file"
    })
}
