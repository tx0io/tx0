use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, FIELD_DECL, FINAL_KW, LONG_KW, PRIMITIVE_TYPE, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, has_supertype, name, owner_type};
use crate::scope::type_child;

/// Serialization reads the version of a class only from a field declared exactly as
/// `static final long serialVersionUID`. A field of that name that is not `static`, not
/// `final` or not a `long` is ignored: the version is computed from the class's shape
/// instead, and changes with every edit, so stored objects stop loading.
///
/// Reported in classes that name `Serializable` or `Externalizable` in their own
/// `implements` clause; elsewhere the name may mean something else. Fields of interfaces
/// are `static final` without saying so.
pub(crate) struct IgnoredSerialVersion(RuleInfo);

impl IgnoredSerialVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-serial-version",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `serialVersionUID` field is not `static final long`, so serialization ignores it",
        ))
    }
}

impl Default for IgnoredSerialVersion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredSerialVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            let Some(declarator) =
                field.children().find(|d| d.kind() == DECLARATOR && name(*d) == Some(b"serialVersionUID"))
            else {
                continue;
            };
            let serializable = owner_type(field)
                .is_some_and(|o| has_supertype(o, "Serializable") || has_supertype(o, "Externalizable"));
            let interface = owner_type(field).is_some_and(|o| o.kind() == tx0_java::kind::INTERFACE_DECL);
            if !serializable || interface {
                continue;
            }
            let long = type_child(field)
                .is_some_and(|t| t.kind() == PRIMITIVE_TYPE && t.child_token(LONG_KW).is_some());
            let mut missing = Vec::new();
            if !has_modifier(field, STATIC_KW) {
                missing.push("`static`");
            }
            if !has_modifier(field, FINAL_KW) {
                missing.push("`final`");
            }
            if !long {
                missing.push("of type `long`");
            }
            if missing.is_empty() {
                continue;
            }
            let Some(name) = declarator.child(tx0_java::kind::NAME) else { continue };
            cx.report(
                name,
                format!("`serialVersionUID` is not {}, so serialization ignores it", missing.join(" or ")),
            )
            .note("declare it `private static final long serialVersionUID`")
            .emit();
        }
    }
}
