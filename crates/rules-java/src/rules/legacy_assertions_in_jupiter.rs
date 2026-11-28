use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::imports;

/// `JUnit` 4's `Assert` takes the message first, `JUnit` 5's `Assertions` last. Mixing them in
/// `JUnit` 5 tests keeps a dependency on `JUnit` 4 and invites messages passed as values.
///
/// Reported is an import of `org.junit.Assert` in a file that imports
/// `org.junit.jupiter.api.Test`.
pub(crate) struct LegacyAssertionsInJupiter(RuleInfo);

impl LegacyAssertionsInJupiter {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-assertions-in-jupiter",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a JUnit 5 test uses the assertions of JUnit 4, whose argument order and messages differ",
        ))
    }
}

impl Default for LegacyAssertionsInJupiter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyAssertionsInJupiter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let all = imports(cx);
        if !all.iter().any(|i| i.path == "org.junit.jupiter.api.Test") {
            return;
        }
        let mut found = Vec::new();
        for import in &all {
            if import.path == "org.junit.Assert" || import.path.starts_with("org.junit.Assert.") {
                found.push(import.node);
            }
        }
        for node in found {
            cx.report(node, "this JUnit 5 test uses the assertions of JUnit 4").emit();
        }
    }
}
