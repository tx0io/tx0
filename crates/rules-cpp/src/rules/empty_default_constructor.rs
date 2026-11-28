use tx0_cpp::kind::{CLASS_SPEC, COMPOUND_STMT, CTOR_INITIALIZER, NAME};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{class_members, class_name, empty_block, params};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Widget() {}` does what the compiler's default constructor would, except that the class is
/// no longer trivially default-constructible. `= default` says so. The fix is offered as
/// unsafe: with `= default`, value-initialization, as in `Widget w{};`, zeroes members that the
/// empty constructor left uninitialized.
pub(crate) struct EmptyDefaultConstructor(RuleInfo);

impl EmptyDefaultConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-default-constructor",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a default constructor has an empty body and no initializers, which `= default` says more plainly",
        ))
    }
}

impl Default for EmptyDefaultConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyDefaultConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            for member in class_members(class) {
                let Some(function) = member.function else { continue };
                if member.name().is_none_or(|n| n.kind() != NAME || n.text() != name)
                    || !params(function).is_empty()
                {
                    continue;
                }
                let Some(block) = member.node.child(COMPOUND_STMT) else { continue };
                if member.node.child(CTOR_INITIALIZER).is_some() || !empty_block(block) {
                    continue;
                }
                let range = block.text_range();
                cx.report(block, "the default constructor has an empty body")
                    .fix(
                        Applicability::Unsafe,
                        "write `= default;`",
                        vec![Edit {
                            span: Span::new(range.start, range.end),
                            replacement: "= default;".to_owned(),
                        }],
                    )
                    .emit();
            }
        }
    }
}
