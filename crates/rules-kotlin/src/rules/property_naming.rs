use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Properties of classes are named in lower camel case. A leading underscore is accepted for
/// a backing property, as in `_state` behind `state`. Constants in objects,
/// companions and at the top level follow their own convention and are left out.
pub(crate) struct PropertyNaming(RuleInfo);

impl PropertyNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "property-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a property of a class is not named in lower camel case",
        ))
    }
}

impl Default for PropertyNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PropertyNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if is_local(decl) || has_modifier(decl, CONST_KW) || has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            match enclosing_class(decl) {
                Some(class) if class.kind() == CLASS_DECL => {}
                _ => continue,
            }
            let Some(name) = decl.child(NAME) else { continue };
            let written = text(name);
            if super::parameter_naming::lower_camel(written) {
                continue;
            }
            cx.report(name, format!("the property `{written}` is not in lower camel case")).emit();
        }
    }
}
