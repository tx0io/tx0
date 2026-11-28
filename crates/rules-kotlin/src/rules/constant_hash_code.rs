use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A constant `hashCode` keeps the contract but turns every `HashMap` and `HashSet` holding
/// these objects into a list, with lookups in linear time.
pub(crate) struct ConstantHashCode(RuleInfo);

impl ConstantHashCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-hash-code",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`hashCode` returns the same constant for every object, which puts all of them in one bucket of a hash table",
        ))
    }
}

impl Default for ConstantHashCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantHashCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if name_of(decl) != Some("hashCode") || !has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let value = if body.kind() == BLOCK {
                match statements(body).as_slice() {
                    [only] if only.kind() == RETURN_EXPR => only.first_child(),
                    _ => None,
                }
            } else {
                Some(body)
            };
            let Some(value) = value else { continue };
            if int_value(value).is_none() {
                continue;
            }
            cx.report(value, "every object has the same hash code").emit();
        }
    }
}
