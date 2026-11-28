use tx0_cpp::kind::{COMPOUND_STMT, CTOR_INITIALIZER, DESTRUCTOR_NAME, FUNCTION_DEF};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{declarator_name, empty_block, function_declarator, last_name};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `~Widget() {}` does what the compiler's destructor would do. `= default` says so and keeps
/// the destructor trivial when the members' destructors are. The fix replaces the body.
pub(crate) struct EmptyDestructor(RuleInfo);

impl EmptyDestructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-destructor",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a destructor has an empty body, which `= default` says more plainly",
        ))
    }
}

impl Default for EmptyDestructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyDestructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('~') {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(name) = function_declarator(def).and_then(declarator_name) else { continue };
            let destructor = name.kind() == DESTRUCTOR_NAME || last_name(name).is_some_and(|(_, d)| d);
            let Some(block) = def.child(COMPOUND_STMT) else { continue };
            if !destructor || def.child(CTOR_INITIALIZER).is_some() || !empty_block(block) {
                continue;
            }
            let range = block.text_range();
            cx.report(block, "the destructor has an empty body")
                .fix(
                    Applicability::Safe,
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
