use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::imports;

/// `Optional`, `Function`, `Predicate` and `Supplier` from `com.google.common.base` predate
/// their JDK counterparts in `java.util` and `java.util.function`, and mixing the two
/// families needs adapters at every boundary. `Charsets` has `StandardCharsets` and the
/// `equal` of `Objects` has `java.util.Objects.equals`.
///
/// Reported is an import of one of these from `com.google.common.base`.
pub(crate) struct LibraryTypeWithJdkEquivalent(RuleInfo);

impl LibraryTypeWithJdkEquivalent {
    pub(crate) fn new() -> Self {
        Self(info(
            "library-type-with-jdk-equivalent",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a type of Google's core libraries is imported for which the JDK has had an equivalent since Java 8",
        ))
    }
}

impl Default for LibraryTypeWithJdkEquivalent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LibraryTypeWithJdkEquivalent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for import in imports(cx) {
            if import.is_static || import.on_demand {
                continue;
            }
            let Some(name) = import.path.strip_prefix("com.google.common.base.") else { continue };
            let jdk = match name {
                "Optional" => "java.util.Optional",
                "Function" => "java.util.function.Function",
                "Predicate" => "java.util.function.Predicate",
                "Supplier" => "java.util.function.Supplier",
                "Charsets" => "java.nio.charset.StandardCharsets",
                "Objects" => "java.util.Objects",
                _ => continue,
            };
            found.push((import.node, jdk));
        }
        for (node, jdk) in found {
            cx.report(node, format!("the JDK has `{jdk}` for this")).emit();
        }
    }
}
