use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, METHOD_DECL, NAME, STATIC_KW, SUPER_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{body, has_modifier, is_method, owner_type, returns_void};
use crate::syntax::Call;

/// A `finalize()` in a class that extends another class and does not call
/// `super.finalize()` skips the cleanup of the superclass, which may hold a native resource
/// of its own.
///
/// Only classes with an `extends` clause are reported: the `finalize` of `Object` does
/// nothing.
pub(crate) struct FinalizeWithoutSuper(RuleInfo);

impl FinalizeWithoutSuper {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalize-without-super",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`finalize()` of a subclass does not call `super.finalize()`",
        ))
    }
}

impl Default for FinalizeWithoutSuper {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizeWithoutSuper {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            if !is_method(method, "finalize", 0) || !returns_void(method) || has_modifier(method, STATIC_KW) {
                continue;
            }
            let extends = owner_type(method)
                .is_some_and(|o| o.kind() == CLASS_DECL && o.child(EXTENDS_CLAUSE).is_some());
            let Some(block) = body(method) else { continue };
            let calls_super = block
                .descendants()
                .filter_map(Call::of)
                .any(|c| c.named("finalize") && c.receiver.is_some_and(|r| r.kind() == SUPER_EXPR));
            if !extends || calls_super {
                continue;
            }
            let Some(name) = method.child(NAME) else { continue };
            cx.report(name, "`finalize()` does not call `super.finalize()`")
                .note("the superclass does not get to release what it holds")
                .emit();
        }
    }
}
