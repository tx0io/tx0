use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{ARRAY_INIT, ARRAY_TYPE, DECLARATOR, NEW_ARRAY_EXPR};

use super::support::initializer;
use crate::scope::type_child;

/// `int[] primes = new int[] {2, 3, 5};` repeats the type that the declaration states;
/// `int[] primes = {2, 3, 5};` means the same.
///
/// Reported is a variable declared with an array type whose initializer is `new T[] {...}`.
/// The fix drops `new T[]`.
pub(crate) struct ExplicitArrayInitializer(RuleInfo);

impl ExplicitArrayInitializer {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-array-initializer",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an array variable is initialized with new and a type that its declaration already gives",
        ))
    }
}

impl Default for ExplicitArrayInitializer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitArrayInitializer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(init) = initializer(declarator).filter(|i| i.kind() == NEW_ARRAY_EXPR) else { continue };
            let Some(array) = init.child(ARRAY_INIT) else { continue };
            let declared = declarator.parent().and_then(type_child).is_some_and(|t| t.kind() == ARRAY_TYPE);
            if declared && declarator.child(tx0_java::kind::DIMS).is_none() {
                found.push((init, array.text_range().start));
            }
        }
        for (init, start) in found {
            let edit = Edit { span: Span::new(init.text_range().start, start), replacement: String::new() };
            cx.report(
                init,
                "the declaration already gives the array type; the initializer alone says the same",
            )
            .fix(Applicability::Safe, "drop the array creation", vec![edit])
            .emit();
        }
    }
}
