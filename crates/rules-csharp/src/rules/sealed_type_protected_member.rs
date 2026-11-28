use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CLASS_DECL, FIELD_DECL, METHOD_DECL, NAME, OVERRIDE_KW, PROPERTY_DECL, PROTECTED_KW, SEALED_KW,
    VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, members, name_text};

use super::info;

/// `protected` grants access to subclasses, and a sealed class has none. A new protected
/// member there is effectively private but says otherwise. Overrides keep their
/// accessibility and are left alone.
pub(crate) struct SealedTypeProtectedMember(RuleInfo);

impl SealedTypeProtectedMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "sealed-type-protected-member",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a sealed class declares a new `protected` member, which no subclass can ever use",
        ))
    }
}

impl Default for SealedTypeProtectedMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SealedTypeProtectedMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if !has_modifier(class, SEALED_KW) {
                continue;
            }
            for member in members(class) {
                if ![METHOD_DECL, PROPERTY_DECL, FIELD_DECL].contains(&member.kind())
                    || !has_modifier(member, PROTECTED_KW)
                    || has_modifier(member, OVERRIDE_KW)
                {
                    continue;
                }
                let at = member
                    .child(NAME)
                    .or_else(|| {
                        member.children().find(|c| c.kind() == VAR_DECLARATOR).and_then(|d| d.child(NAME))
                    })
                    .unwrap_or(member);
                let name = String::from_utf8_lossy(at.text()).into_owned();
                let class_name = name_text(class);
                cx.report(at, format!("`{name}` is protected in the sealed class `{class_name}`")).emit();
            }
        }
    }
}
