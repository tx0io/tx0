use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `import org.example.*` hides where each name comes from and can make code stop compiling
/// when the package adds a name that clashes with another import.
pub(crate) struct WildcardImport(RuleInfo);

impl WildcardImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "wildcard-import",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an import brings in every name of a package with `*`",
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
        for import in cx.nodes_of(IMPORT_DIRECTIVE) {
            if import.child_token(STAR).is_none() {
                continue;
            }
            let Some(name) = import.child(QUALIFIED_NAME) else { continue };
            cx.report(import, format!("every name of `{}` is imported", one_line(name))).emit();
        }
    }
}
