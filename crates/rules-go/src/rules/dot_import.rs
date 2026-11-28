use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{DOT, IMPORT_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// `import . "strings"`: every exported name of the package can be used without its
/// package, so a reader cannot tell where `Split` comes from, and a later version of the
/// package can add a name that clashes with one of this file.
///
/// Reported are imports with the name `.` in files other than tests, where the form is
/// sometimes used for test helpers.
pub(crate) struct DotImport(RuleInfo);

impl DotImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "dot-import",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a package is imported with `.`, which hides where its names come from",
        ))
    }
}

impl Default for DotImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DotImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") || !cx.text().contains(". \"") {
            return;
        }
        for spec in cx.nodes_of(IMPORT_SPEC) {
            if spec.child_token(DOT).is_some() {
                cx.report(spec, "the names of this package are used without its name")
                    .note("import it under its name")
                    .emit();
            }
        }
    }
}
