use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::imports;

/// `import java.util.*;` hides which classes a file uses, and a class added to the package
/// later can clash with a name of the file and stop it from compiling. Static imports on
/// demand are reported as well.
pub(crate) struct WildcardImport(RuleInfo);

impl WildcardImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "import-on-demand",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "every class of a package is imported with `*`",
        ))
    }
}

impl Default for WildcardImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WildcardImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> =
            imports(cx).into_iter().filter(|d| d.on_demand).map(|d| (d.node, d.path)).collect();
        for (node, path) in found {
            cx.report(node, format!("everything in `{path}` is imported with `*`"))
                .note("importing each class by name shows what the file uses and cannot clash later")
                .emit();
        }
    }
}
