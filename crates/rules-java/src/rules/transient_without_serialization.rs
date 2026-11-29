use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, DECLARATOR, FIELD_DECL, TRANSIENT_KW};

use crate::decl;

/// `transient` only tells Java serialization to skip a field. In a class that implements
/// nothing and extends nothing, which therefore is not `Serializable`, the keyword has no
/// effect and suggests a role the class does not have.
///
/// Reported is a transient field in a class without supertypes.
pub(crate) struct TransientWithoutSerialization(RuleInfo);

impl TransientWithoutSerialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "transient-without-serialization",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a field is transient in a class that cannot be serializable",
        ))
    }
}

impl Default for TransientWithoutSerialization {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TransientWithoutSerialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            if !decl::has_modifier(field, TRANSIENT_KW) {
                continue;
            }
            let Some(class) = decl::owner_type(field).filter(|c| c.kind() == CLASS_DECL) else { continue };
            if decl::supertypes(class).next().is_none() && decl::owner_type(class).is_none() {
                for declarator in field.children().filter(|c| c.kind() == DECLARATOR) {
                    found.push((declarator, "`transient` has no effect in a class that is not serializable"));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
