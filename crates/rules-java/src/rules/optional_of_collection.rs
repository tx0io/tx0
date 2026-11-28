use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ARRAY_TYPE, METHOD_DECL, TYPE_ARGS};

use crate::decl;

/// An empty collection already says that there is nothing, so `Optional<List<Order>>`
/// gives callers two ways to express absence and two checks to make. Returning an empty
/// list is simpler.
///
/// Reported is a method whose return type is `Optional` of a `List`, `Set`, `Map`,
/// `Collection` or an array.
pub(crate) struct OptionalOfCollection(RuleInfo);

impl OptionalOfCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-wrapped-container",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method hands back an Optional around a collection, map or array",
        ))
    }
}

impl Default for OptionalOfCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OptionalOfCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(ty) = decl::return_type(method) else { continue };
            if decl::simple_name(ty) != Some(b"Optional") {
                continue;
            }
            let Some(inner) = ty.child(TYPE_ARGS).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            let container = inner.kind() == ARRAY_TYPE
                || decl::simple_name(inner)
                    .is_some_and(|n| [&b"List"[..], b"Set", b"Map", b"Collection"].contains(&n));
            if container {
                found.push((
                    ty,
                    "an empty collection already expresses absence; `Optional` adds a second way",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
