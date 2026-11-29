use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, DECLARATOR, FIELD_DECL, FINAL_KW, PUBLIC_KW, STATIC_KW};

use crate::decl;

/// A public mutable field lets any code change the object's state without the class
/// knowing, so it cannot check values, keep fields consistent or change its
/// representation later.
///
/// Reported is a public field of a class that is neither static nor final.
pub(crate) struct PublicInstanceField(RuleInfo);

impl PublicInstanceField {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-instance-field",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class has a public field that is neither static nor final",
        ))
    }
}

impl Default for PublicInstanceField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicInstanceField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            if decl::owner_type(field).is_none_or(|c| c.kind() != CLASS_DECL) {
                continue;
            }
            if decl::has_modifier(field, PUBLIC_KW)
                && !decl::has_modifier(field, STATIC_KW)
                && !decl::has_modifier(field, FINAL_KW)
            {
                for declarator in field.children().filter(|c| c.kind() == DECLARATOR) {
                    found.push((
                        declarator,
                        format!("`{}` can be changed by any code", decl::name_text(declarator)),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
