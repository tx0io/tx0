use tx0_cpp::kind::{AMP2, CLASS_SPEC, EQ, NAME, OPERATOR_NAME, REFERENCE_DECLARATOR};

use crate::cxx::{class_members, class_name, params};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::vector` and other containers move elements on reallocation only when the move
/// constructor cannot throw; otherwise they copy, to keep their strong exception guarantee.
/// A move operation that does not throw says so with `noexcept`. Defaulted and deleted
/// operations are left alone.
pub(crate) struct MoveOperationWithoutNoexcept(RuleInfo);

impl MoveOperationWithoutNoexcept {
    pub(crate) fn new() -> Self {
        Self(info(
            "move-operation-without-noexcept",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a move constructor or move assignment is not `noexcept`, so containers copy elements instead of moving them",
        ))
    }
}

impl Default for MoveOperationWithoutNoexcept {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MoveOperationWithoutNoexcept {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("&&") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            for member in class_members(class) {
                let Some(function) = member.function else { continue };
                let Some(declared) = member.name() else { continue };
                let constructor = declared.kind() == NAME && declared.text() == name;
                let assignment = declared.kind() == OPERATOR_NAME
                    && declared.child_tokens().nth(1).is_some_and(|t| t.kind() == EQ);
                let all = params(function);
                let [only] = all.as_slice() else { continue };
                let moving = only
                    .children()
                    .any(|c| c.kind() == REFERENCE_DECLARATOR && c.child_token(AMP2).is_some())
                    && only
                        .child(tx0_cpp::kind::SPECIFIERS)
                        .and_then(|s| s.child(tx0_cpp::kind::TYPEDEF_NAME))
                        .and_then(crate::cxx::segments)
                        .is_some_and(|s| s.last() == Some(&name));
                if !(constructor || assignment) || !moving || member.defaulted().is_some() {
                    continue;
                }
                if function.child(tx0_cpp::kind::NOEXCEPT_SPEC).is_some() {
                    continue;
                }
                let what = if constructor { "move constructor" } else { "move assignment" };
                cx.report(declared, format!("the {what} is not `noexcept`"))
                    .note("add `noexcept` if it cannot throw, so that containers move instead of copying")
                    .emit();
            }
        }
    }
}
