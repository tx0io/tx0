use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::calls_named;

/// `mapper.enableDefaultTyping()` makes a Jackson `ObjectMapper` create objects of any
/// class named in the JSON it reads. A document from outside can then name a class whose
/// construction or setters run code, which is a known path to remote code execution
/// (CWE-502). Typing limited by a `PolymorphicTypeValidator`, or none, keeps the classes
/// under the program's control.
pub(crate) struct DefaultTypingEnabled(RuleInfo);

impl DefaultTypingEnabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-typing-enabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "a JSON mapper is told to create objects of any class the input names",
        ))
    }
}

impl Default for DefaultTypingEnabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultTypingEnabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["enableDefaultTyping"]) {
            if !call.named("enableDefaultTyping") || call.receiver.is_none() {
                continue;
            }
            cx.report(expr, "the mapper creates objects of any class the input names")
                .note("restrict the classes with a `PolymorphicTypeValidator`")
                .emit();
        }
    }
}
