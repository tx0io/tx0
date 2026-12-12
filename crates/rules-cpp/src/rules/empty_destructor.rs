use tx0_cpp::kind::{CLASS_SPEC, COMPOUND_STMT, CTOR_INITIALIZER, DESTRUCTOR_NAME, FUNCTION_DEF, UNION_KW};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{declarator_name, empty_block, function_declarator, last_name};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `~Widget() {}` does what the compiler's destructor would do. `= default` says so and keeps
/// the destructor trivial when the members' destructors are. The fix replaces the body.
///
/// Unions and classes with union members are left alone: there a member with a destructor of
/// its own makes `= default` a deleted destructor. So are destructors defined outside their
/// class in files that have unions, since the class is not at hand.
pub(crate) struct EmptyDestructor(RuleInfo);

impl EmptyDestructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-destructor",
            Tier::All,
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
            let class = def.ancestors().find(|a| a.kind() == CLASS_SPEC);
            let unions = match class {
                Some(class) => std::iter::once(class)
                    .chain(class.descendants())
                    .any(|c| c.kind() == CLASS_SPEC && c.child_token(UNION_KW).is_some()),
                None => cx.text().contains("union"),
            };
            if unions {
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
