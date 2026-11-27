use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, FOR_INIT, LOCAL_VAR_DECL};

/// `int width, height = 0;` reads as if both were set to 0, but only `height` is, and
/// `int[] a, b[]` gives the two variables different types. One variable per declaration
/// leaves no doubt.
///
/// Reported is a field or local variable declaration with more than one variable, outside
/// the head of a `for` loop.
pub(crate) struct MultipleDeclarators(RuleInfo);

impl MultipleDeclarators {
    pub(crate) fn new() -> Self {
        Self(info(
            "multiple-declarators",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "several variables are declared in one declaration",
        ))
    }
}

impl Default for MultipleDeclarators {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MultipleDeclarators {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [FIELD_DECL, LOCAL_VAR_DECL] {
            for decl in cx.nodes_of(kind) {
                if decl.parent().is_some_and(|p| p.kind() == FOR_INIT) {
                    continue;
                }
                if let Some(second) = decl.children().filter(|c| c.kind() == DECLARATOR).nth(1) {
                    found.push((second, "a second variable in the same declaration"));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
