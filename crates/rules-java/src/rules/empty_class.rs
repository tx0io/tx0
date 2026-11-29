use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_BODY, CLASS_DECL, MODIFIERS, TYPE_PARAMS};

use crate::decl;

/// A class with an empty body, no supertypes and no annotations does nothing a reader
/// can see: it is a placeholder that was never filled, or left after its content moved.
///
/// Reported is such a class.
pub(crate) struct EmptyClass(RuleInfo);

impl EmptyClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-class",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class declares nothing and extends nothing",
        ))
    }
}

impl Default for EmptyClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let empty = class
                .child(CLASS_BODY)
                .is_some_and(|b| b.first_child().is_none() && !crate::rules::support::has_comment(b));
            let annotated = class.child(MODIFIERS).is_some_and(|m| m.children().next().is_some());
            if empty
                && !annotated
                && decl::supertypes(class).next().is_none()
                && class.child(TYPE_PARAMS).is_none()
            {
                found.push((
                    class.child(tx0_java::kind::NAME).unwrap_or(class),
                    "this class declares nothing",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
