use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `class Cache()` declares the constructor that `class Cache` has anyway. The parentheses are
/// needed only with modifiers or annotations on the constructor, or next to secondary
/// constructors, which are left alone.
pub(crate) struct EmptyPrimaryConstructor(RuleInfo);

impl EmptyPrimaryConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-primary-constructor",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class declares an empty primary constructor `()`",
        ))
    }
}

impl Default for EmptyPrimaryConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyPrimaryConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(CLASS_DECL) {
            let Some(ctor) = decl.child(PRIMARY_CONSTRUCTOR) else { continue };
            if ctor.child_token(CONSTRUCTOR_KW).is_some()
                || ctor.child(MODIFIERS).is_some()
                || !params(decl).is_empty()
            {
                continue;
            }
            let secondary = decl
                .child(CLASS_BODY)
                .is_some_and(|b| b.children().any(|c| c.kind() == SECONDARY_CONSTRUCTOR));
            if secondary || recovered(ctor) {
                continue;
            }
            cx.report(ctor, "the empty primary constructor can be left out")
                .fix(Applicability::Safe, "remove `()`", vec![tx0_rule::replace(ctor, "")])
                .emit();
        }
    }
}
