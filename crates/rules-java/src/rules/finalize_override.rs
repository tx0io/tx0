use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, NAME, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, is_method, returns_void};

/// `protected void finalize()` runs at an unknown time after the object becomes
/// unreachable, possibly never, on a thread of the collector's choosing, and slows down
/// collection of every such object. Finalization is deprecated for removal; a `Cleaner`
/// or `try`-with-resources releases resources reliably.
pub(crate) struct FinalizeOverride(RuleInfo);

impl FinalizeOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalize-override",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class overrides `finalize()`, which is deprecated and unreliable",
        ))
    }
}

impl Default for FinalizeOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizeOverride {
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
            let Some(name) = method.child(NAME) else { continue };
            cx.report(name, "`finalize()` is overridden")
                .note(
                    "finalization may never run; release resources with `try`-with-resources or a `Cleaner`",
                )
                .emit();
        }
    }
}
