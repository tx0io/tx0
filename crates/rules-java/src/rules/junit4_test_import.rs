use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::imports;

/// `JUnit` 4 is in maintenance; `JUnit` 5 adds nested and parameterized tests and extensions
/// in place of runners and rules. Moving a test over starts with its annotations.
///
/// Reported is an import of `org.junit.Test`, `org.junit.Before`, `org.junit.After`,
/// `org.junit.BeforeClass`, `org.junit.AfterClass` or `org.junit.Ignore`.
pub(crate) struct Junit4TestImport(RuleInfo);

impl Junit4TestImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "junit4-test-import",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a test uses the annotations of JUnit 4, whose successor JUnit 5 runs tests with more features and no longer develops the old ones",
        ))
    }
}

impl Default for Junit4TestImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Junit4TestImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for import in imports(cx) {
            let old = matches!(
                import.path.as_str(),
                "org.junit.Test"
                    | "org.junit.Before"
                    | "org.junit.After"
                    | "org.junit.BeforeClass"
                    | "org.junit.AfterClass"
                    | "org.junit.Ignore"
            );
            if old && !import.is_static {
                found.push(import.node);
            }
        }
        for node in found {
            cx.report(node, "this is an annotation of JUnit 4").emit();
        }
    }
}
