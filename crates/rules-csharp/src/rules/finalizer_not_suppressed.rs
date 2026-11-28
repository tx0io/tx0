use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, DESTRUCTOR_DECL, METHOD_DECL, NAME, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, members, name};

use super::info;

/// After `Dispose` has released everything, the finalizer has nothing left to do, but unless
/// `GC.SuppressFinalize(this)` tells the runtime so, the object still waits in the
/// finalization queue and survives one more collection. The rule reports a public
/// parameterless `Dispose` in a class that declares a finalizer, when neither it nor any
/// other member of the class calls `GC.SuppressFinalize`.
pub(crate) struct FinalizerNotSuppressed(RuleInfo);

impl FinalizerNotSuppressed {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalizer-not-suppressed",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a class with a finalizer has a `Dispose()` that does not call `GC.SuppressFinalize`",
        ))
    }
}

impl Default for FinalizerNotSuppressed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizerNotSuppressed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["~"]) {
            return;
        }
        for class in cx.nodes_of(CLASS_DECL) {
            if !members(class).any(|m| m.kind() == DESTRUCTOR_DECL) {
                continue;
            }
            let dispose = members(class).find(|m| {
                m.kind() == METHOD_DECL
                    && name(*m) == Some(b"Dispose")
                    && !m.child(PARAM_LIST).is_some_and(|l| l.children().any(|p| p.kind() == PARAM))
            });
            let Some(dispose) = dispose else { continue };
            let suppressed = class.descendants().filter_map(Call::of).any(|c| c.named("SuppressFinalize"));
            if !suppressed {
                cx.report(
                    dispose.child(NAME).unwrap_or(dispose),
                    "`Dispose` does not call `GC.SuppressFinalize(this)`, though the class has a finalizer",
                )
                .emit();
            }
        }
    }
}
