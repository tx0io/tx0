use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG, ARG_LIST, INITIALIZER_EXPR, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::types::{type_child, type_text};

use super::info;

/// The parameterless constructor of `Guid` gives `Guid.Empty`, all zeros, like every
/// struct's default value. Code that wants a fresh identifier calls `Guid.NewGuid()`; code
/// that wants the empty one reads more clearly as `Guid.Empty`.
pub(crate) struct EmptyGuidCreated(RuleInfo);

impl EmptyGuidCreated {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-guid-created",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`new Guid()` creates the all-zero GUID, where `Guid.NewGuid()` was likely meant",
        ))
    }
}

impl Default for EmptyGuidCreated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyGuidCreated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Guid"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            let Some(ty) = type_child(new).map(type_text) else { continue };
            if ty != "Guid" && ty != "System.Guid" {
                continue;
            }
            let empty = new.child(ARG_LIST).is_some_and(|a| !a.children().any(|c| c.kind() == ARG));
            if empty && new.child(INITIALIZER_EXPR).is_none() {
                cx.report(new, "`new Guid()` is the empty GUID")
                    .note("use `Guid.NewGuid()` for a new one, or `Guid.Empty`")
                    .emit();
            }
        }
    }
}
