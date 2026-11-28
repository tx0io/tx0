use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::MODULE_KW;

use super::support::imports;

/// Imports read best in groups: module imports first, as they bring in the most, then the
/// imports of types, then static imports, or static imports before types, but each kind
/// together.
///
/// Reported is a module import after an import of another kind, and an import that starts
/// a second group of static or of non-static imports.
pub(crate) struct ImportKindOrder(RuleInfo);

impl ImportKindOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "import-kind-order",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "imports of different kinds are interleaved, or a module import comes after other imports",
        ))
    }
}

impl Default for ImportKindOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImportKindOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let mut seen_other = false;
        let mut last: Option<bool> = None;
        let mut groups_seen = [false, false];
        for import in imports(cx) {
            if import.node.child_token(MODULE_KW).is_some() {
                if seen_other {
                    found.push((import.node, "this module import comes after other imports"));
                }
                continue;
            }
            seen_other = true;
            let kind = import.is_static;
            if last != Some(kind) {
                if groups_seen[usize::from(kind)] {
                    found.push((import.node, "this import starts a second group of its kind"));
                }
                groups_seen[usize::from(kind)] = true;
                last = Some(kind);
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
