use tx0_cpp::kind::{ARG_LIST, EQ, INIT_DECLARATOR, NEW_EXPR, POINTER_DECLARATOR, TYPE_NAME};

use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A raw pointer that owns what `new` made needs a `delete` on every path, exceptions included.
/// A `std::unique_ptr` or a container frees the object by itself. Placement `new` is left
/// alone.
pub(crate) struct OwningRawPointer(RuleInfo);

impl OwningRawPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "owning-raw-pointer",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a variable of raw pointer type is initialized with `new`, so the code has to remember to delete it",
        ))
    }
}

impl Default for OwningRawPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OwningRawPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("new") {
            return;
        }
        for init in cx.nodes_of(INIT_DECLARATOR) {
            if init.first_child().is_none_or(|d| d.kind() != POINTER_DECLARATOR)
                || init.child_token(EQ).is_none()
            {
                continue;
            }
            let Some(value) = init.children().last().map(unparen).filter(|v| v.kind() == NEW_EXPR) else {
                continue;
            };
            let placement = match (value.child(ARG_LIST), value.child(TYPE_NAME)) {
                (Some(args), Some(ty)) => args.text_range().start < ty.text_range().start,
                _ => false,
            };
            if placement || init.ancestors().all(|a| a.kind() != tx0_cpp::kind::COMPOUND_STMT) {
                continue;
            }
            cx.report(value, "the object made with `new` is owned by a raw pointer")
                .note("hold it in a `std::unique_ptr`, or use a container")
                .emit();
        }
    }
}
