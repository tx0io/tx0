use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::imports;
use crate::scope::Scopes;

/// Classes in `sun.*` and `com.sun.*.internal` packages are implementation details of the
/// JDK. They change or disappear between releases without notice, are hidden by the module
/// system, and are missing from other JDK builds.
///
/// Files of the JDK itself, in `java.*`, `javax.*`, `jdk.*` or an internal package, are
/// left alone.
pub(crate) struct InternalApiImport(RuleInfo);

impl InternalApiImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "internal-api-import",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class of the JDK's internal packages is imported",
        ))
    }
}

impl Default for InternalApiImport {
    fn default() -> Self {
        Self::new()
    }
}

fn internal(path: &str) -> bool {
    path.starts_with("sun.") || (path.starts_with("com.sun.") && path.split('.').any(|p| p == "internal"))
}

impl Rule for InternalApiImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let own = scopes.package().is_some_and(|p| {
            internal(&format!("{p}."))
                || p.starts_with("java.")
                || p.starts_with("jdk.")
                || p.starts_with("javax.")
        });
        if own {
            return;
        }
        let found: Vec<_> =
            imports(cx).into_iter().filter(|d| internal(&d.path)).map(|d| (d.node, d.path)).collect();
        for (node, path) in found {
            cx.report(node, format!("`{path}` is an internal class of the JDK"))
                .note("internal classes can change or vanish in any release")
                .emit();
        }
    }
}
