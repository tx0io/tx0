use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CONSTRUCTOR_DECL, FIELD_DECL, METHOD_DECL, NAME};

use super::local_types::TYPE_DECLS;

/// Deprecated code stays until someone removes it, and keeps costing upkeep until then.
/// This rule lists each deprecated declaration so that its removal can be planned.
pub(crate) struct DeprecatedDeclaration(RuleInfo);

impl DeprecatedDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "pending-removal",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a declaration is marked `@Deprecated`, so it is code waiting to be removed",
        ))
    }
}

impl Default for DeprecatedDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in TYPE_DECLS.iter().copied().chain([METHOD_DECL, CONSTRUCTOR_DECL, FIELD_DECL]) {
            for node in cx.nodes_of(kind) {
                if crate::decl::annotated(node, "Deprecated") {
                    found.push(node.child(NAME).unwrap_or(node));
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for node in found {
            cx.report(node, "this declaration is deprecated").emit();
        }
    }
}
