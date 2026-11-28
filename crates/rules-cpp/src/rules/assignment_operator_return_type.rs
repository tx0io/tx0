use tx0_cpp::kind::{CLASS_SPEC, EQ, OPERATOR_NAME, REFERENCE_DECLARATOR, TRAILING_RETURN};

use crate::cxx::class_members;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `a = b = c` and the conventions of the standard library expect `operator=` to return a
/// reference to the object assigned, `T &`. Returning by value copies the object on every
/// assignment, and returning `void` breaks chains.
pub(crate) struct AssignmentOperatorReturnType(RuleInfo);

impl AssignmentOperatorReturnType {
    pub(crate) fn new() -> Self {
        Self(info(
            "assignment-operator-return-type",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an assignment operator returns something other than a reference to its class",
        ))
    }
}

impl Default for AssignmentOperatorReturnType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssignmentOperatorReturnType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("operator") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            for member in class_members(class) {
                let Some(function) = member.function else { continue };
                let Some(name) = member.name().filter(|n| n.kind() == OPERATOR_NAME) else { continue };
                let tokens: Vec<_> = name.child_tokens().collect();
                if tokens.len() != 2 || tokens[1].kind() != EQ {
                    continue;
                }
                let by_reference = function.parent().is_some_and(|p| p.kind() == REFERENCE_DECLARATOR)
                    || function.child(TRAILING_RETURN).is_some();
                if by_reference || member.defaulted().is_some() {
                    continue;
                }
                cx.report(name, "this assignment operator does not return a reference to the object")
                    .note("return `*this` as `T &`")
                    .emit();
            }
        }
    }
}
