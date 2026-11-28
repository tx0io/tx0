use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{IMPORT_DECL, NAMESPACE_IMPORT, STRING};

use super::info;

/// A namespace import hides which exports a file actually uses, so readers and tools see
/// a dependency on the whole module. Named imports list them.
///
/// Reported are `import * as name` declarations, except of modules that are commonly
/// used as namespaces and are not tree-shaken, such as `react`, `path` and `fs`.
pub(crate) struct NamespaceImport(RuleInfo);

impl NamespaceImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "namespace-import",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "everything a module exports is imported under one name with `import * as`",
        ))
    }
}

impl Default for NamespaceImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NamespaceImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for import in cx.nodes_of(IMPORT_DECL) {
            if !import.descendants().any(|n| n.kind() == NAMESPACE_IMPORT)
                || import.child_token(tx0_ts::kind::TYPE_KW).is_some()
            {
                continue;
            }
            let source = import
                .child_tokens()
                .find(|t| t.kind() == STRING)
                .and_then(|t| crate::syntax::string_value(t.text()))
                .unwrap_or_default();
            cx.report(import, format!("this imports everything `{source}` exports under one name")).emit();
        }
    }
}
