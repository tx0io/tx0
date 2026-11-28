use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, ASSIGN_EXPR, INDEX_EXPR, NAME, NAME_REF};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{operation, string_constant, unparen};

/// An array stores its elements under numeric keys. A string key such as `list["total"]`
/// adds a plain property that `length`, iteration, `map` and `JSON.stringify` all ignore, so
/// the value seems lost. An object or a `Map` holds named values.
///
/// Reported are assignments to an element of a local `const` or `let` initialized with an
/// array literal whose key is a string that is not a number.
pub(crate) struct NamedIndexOnArray(RuleInfo);

impl NamedIndexOnArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "named-index-on-array",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an array is given a property with a non-numeric key, which array methods and JSON ignore",
        ))
    }
}

impl Default for NamedIndexOnArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NamedIndexOnArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let target = unparen(op.left);
            if target.kind() != INDEX_EXPR {
                continue;
            }
            let (Some(object), Some(key)) = (target.first_child().map(unparen), target.children().nth(1))
            else {
                continue;
            };
            let Some(key) = string_constant(key).filter(|k| k.parse::<f64>().is_err()) else { continue };
            if object.kind() != NAME_REF {
                continue;
            }
            let Target::Variable(var) = scopes.resolve(object) else { continue };
            let array = scopes.bindings(var).any(|b| {
                b.node.first_child().is_some_and(|n| n.kind() == NAME)
                    && b.node.children().last().map(unparen).is_some_and(|v| v.kind() == ARRAY_EXPR)
            });
            if array {
                cx.report(
                    target,
                    format!("`{key}` is a named property of an array, which array methods ignore"),
                )
                .emit();
            }
        }
    }
}
