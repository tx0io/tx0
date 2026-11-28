use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, ATTRIBUTE_ARGS, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use super::info;

/// The compiler shows the message of `[Obsolete]` at every use of the member. Without one,
/// callers learn that they should move away but not where to.
pub(crate) struct ObsoleteWithoutMessage(RuleInfo);

impl ObsoleteWithoutMessage {
    pub(crate) fn new() -> Self {
        Self(info(
            "obsolete-without-message",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`[Obsolete]` is applied without a message saying what to use instead",
        ))
    }
}

impl Default for ObsoleteWithoutMessage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObsoleteWithoutMessage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for attr in cx.nodes_of(ATTRIBUTE) {
            let Some(name) = attr.child(NAMED_TYPE) else { continue };
            let text = name.text();
            if text != b"Obsolete" && text != b"ObsoleteAttribute" && text != b"System.Obsolete" {
                continue;
            }
            if attr.child(ATTRIBUTE_ARGS).is_some_and(|a| a.children().next().is_some()) {
                continue;
            }
            cx.report(attr, "`[Obsolete]` has no message").note("say what to use instead").emit();
        }
    }
}
