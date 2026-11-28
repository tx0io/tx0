use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, DIMS, METHOD_DECL, PARAM};

/// `int counts[]` and `String names()[]` are allowed for the comfort of C programmers, but
/// put part of the type after the name, where a reader of the type does not look.
/// `int[] counts` keeps the whole type together.
///
/// Reported is a variable, field or parameter with brackets after its name, and a method
/// with brackets after its parameters.
pub(crate) struct CStyleArray(RuleInfo);

impl CStyleArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "c-style-array",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "array brackets follow the name of a variable or the parameters of a method instead of the type",
        ))
    }
}

impl Default for CStyleArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CStyleArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [DECLARATOR, PARAM, METHOD_DECL] {
            for node in cx.nodes_of(kind) {
                if node.child(DIMS).is_some() {
                    let target = node.child(tx0_java::kind::NAME).unwrap_or(node);
                    found.push((target, "the array brackets belong to the type, not after the name"));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
