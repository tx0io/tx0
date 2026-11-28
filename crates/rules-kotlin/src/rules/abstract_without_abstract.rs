use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// An abstract class with only concrete members cannot be created, though nothing in it is
/// left for subclasses to fill in. It is either meant to be open, or a member lost its
/// `abstract`. Classes that extend or implement another type are left out, as they may
/// inherit abstract members.
pub(crate) struct AbstractWithoutAbstract(RuleInfo);

impl AbstractWithoutAbstract {
    pub(crate) fn new() -> Self {
        Self(info(
            "abstract-class-without-abstract-member",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an abstract class declares no abstract member",
        ))
    }
}

impl Default for AbstractWithoutAbstract {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbstractWithoutAbstract {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if !has_modifier(class, ABSTRACT_KW) || class.child(SUPERTYPE_LIST).is_some() {
                continue;
            }
            let Some(body) = class.child(CLASS_BODY) else { continue };
            let has_abstract = body
                .children()
                .any(|m| matches!(m.kind(), FUN_DECL | PROPERTY_DECL) && has_modifier(m, ABSTRACT_KW));
            if has_abstract || body.children().next().is_none() {
                continue;
            }
            let Some(name) = class.child(NAME) else { continue };
            cx.report(name, format!("`{}` is abstract but declares no abstract member", text(name))).emit();
        }
    }
}
