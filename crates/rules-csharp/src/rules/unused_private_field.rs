use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CLASS_DECL, EVENT_FIELD_DECL, FIELD_DECL, INTERNAL_KW, NAME, PROTECTED_KW, PUBLIC_KW, STRUCT_DECL,
    VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{attributes, has_modifier, has_word_modifier, ident_count, members};

use super::info;

/// A private field that no code reads or writes is dead weight: it costs memory in every
/// instance and suggests a dependency that does not exist. The rule counts uses by name in
/// the whole file; partial types, fields with attributes, fields of structs with an explicit
/// layout, and files that use reflection by name are left alone.
pub(crate) struct UnusedPrivateField(RuleInfo);

impl UnusedPrivateField {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-private-field",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a private field is never used",
        ))
    }
}

impl Default for UnusedPrivateField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedPrivateField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.text().contains("nameof(") && cx.text().contains("GetField") {
            return;
        }
        for kind in [CLASS_DECL, STRUCT_DECL] {
            for ty in cx.nodes_of(kind) {
                if has_word_modifier(ty, "partial") || !attributes(ty).is_empty() && kind == STRUCT_DECL {
                    continue;
                }
                for field in members(ty).filter(|m| m.kind() == FIELD_DECL || m.kind() == EVENT_FIELD_DECL) {
                    if [PUBLIC_KW, PROTECTED_KW, INTERNAL_KW].iter().any(|k| has_modifier(field, *k))
                        || !attributes(field).is_empty()
                    {
                        continue;
                    }
                    for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                        let Some(name) = declarator.child(NAME) else { continue };
                        let uses = ident_count(cx, name.text());
                        if uses <= 1 {
                            let shown = String::from_utf8_lossy(name.text()).into_owned();
                            cx.report(name, format!("the private field `{shown}` is never used")).emit();
                        }
                    }
                }
            }
        }
    }
}
