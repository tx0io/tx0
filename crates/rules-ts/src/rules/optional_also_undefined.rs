use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{PARAM, PROPERTY_DECL, PROPERTY_SIGNATURE, QUESTION, TYPE_ANNOTATION, UNION_TYPE};

use super::info;
use crate::syntax::{recovered, simple_type_name};

/// `function draw(color?: string | undefined)`: `?` already adds `undefined` to the type of
/// a parameter or property, so writing it into the type as well says the same twice.
///
/// Properties are reported too, although with `exactOptionalPropertyTypes` the two forms
/// differ for them, which is why the rule is strict.
pub(crate) struct OptionalAlsoUndefined(RuleInfo);

impl OptionalAlsoUndefined {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-also-undefined",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a parameter or property marked `?` also lists `undefined` in its type",
        ))
    }
}

impl Default for OptionalAlsoUndefined {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OptionalAlsoUndefined {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [PARAM, PROPERTY_DECL, PROPERTY_SIGNATURE] {
            for node in cx.nodes_of(kind) {
                if node.child_token(QUESTION).is_none() {
                    continue;
                }
                let Some(union) = node.child(TYPE_ANNOTATION).and_then(|a| a.children().next()) else {
                    continue;
                };
                if union.kind() != UNION_TYPE || recovered(node) {
                    continue;
                }
                let Some(undefined) = union.children().find(|m| simple_type_name(*m) == Some("undefined"))
                else {
                    continue;
                };
                cx.report(undefined, "`?` already allows `undefined` here").emit();
            }
        }
    }
}
