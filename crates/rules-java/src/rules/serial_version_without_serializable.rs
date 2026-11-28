use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, DECLARATOR, FIELD_DECL, NAME};

use crate::decl;

/// `serialVersionUID` matters only to serializable classes. In a class that names no
/// supertype it is a leftover, or a sign that `implements Serializable` was forgotten.
///
/// Reported is a `serialVersionUID` field in a class without `extends` and `implements`.
pub(crate) struct SerialVersionWithoutSerializable(RuleInfo);

impl SerialVersionWithoutSerializable {
    pub(crate) fn new() -> Self {
        Self(info(
            "serial-version-without-serializable",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class declares `serialVersionUID` but implements no interface and extends no class, so it cannot be serializable",
        ))
    }
}

impl Default for SerialVersionWithoutSerializable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SerialVersionWithoutSerializable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !super::local_types::stands_alone(class) {
                continue;
            }
            for field in decl::members(class)
                .filter(|m| m.kind() == FIELD_DECL && decl::has_modifier(*m, tx0_java::kind::STATIC_KW))
            {
                for declarator in field.children().filter(|d| d.kind() == DECLARATOR) {
                    if let Some(name) = declarator.child(NAME).filter(|n| n.text() == b"serialVersionUID") {
                        found.push(name);
                    }
                }
            }
        }
        for name in found {
            cx.report(name, "this class is not serializable, so the serialVersionUID has no use").emit();
        }
    }
}
