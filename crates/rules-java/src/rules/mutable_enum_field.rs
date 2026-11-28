use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, ENUM_DECL, FIELD_DECL, FINAL_KW, NAME, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, owner_type};

/// The constants of an enum exist once per program and are shared by every thread and
/// every caller. An instance field that is not `final` makes them shared mutable state:
/// a change made through one use of `Color.RED` shows up everywhere, without any
/// synchronization.
pub(crate) struct MutableEnumField(RuleInfo);

impl MutableEnumField {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-enum-field",
            Tier::Recommended,
            Level::Warning,
            &["smell", "concurrency"],
            "an enum has an instance field that is not `final`, making its constants shared mutable state",
        ))
    }
}

impl Default for MutableEnumField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableEnumField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if owner_type(field).is_none_or(|o| o.kind() != ENUM_DECL) {
                continue;
            }
            if has_modifier(field, FINAL_KW) || has_modifier(field, STATIC_KW) {
                continue;
            }
            for declarator in field.children().filter(|d| d.kind() == DECLARATOR) {
                let Some(name) = declarator.child(NAME) else { continue };
                let text = cx.text_of(name).to_owned();
                cx.report(name, format!("`{text}` can change, and every use of the enum constant shares it"))
                    .note("make the field `final`")
                    .emit();
            }
        }
    }
}
