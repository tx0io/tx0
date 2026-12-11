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
            Tier::All,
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
            let Some(declared) = declarator.parent().and_then(type_child).filter(|t| t.kind() == ARRAY_TYPE)
            else {
                continue;
            };
            if declarator.child(tx0_java::kind::DIMS).is_none() {
                // `{...}` alone creates an array of the declared type; that is the same array
                // only when `new` names that type, and it compiles only when the type is not
                // generic.
                let created = &cx.text()[init.text_range().start as usize..array.text_range().start as usize];
                let created = created.trim_start().strip_prefix("new").unwrap_or(created);
                let same = squeezed(created) == squeezed(cx.text_of(declared)) && !created.contains('<');
                found.push((init, array.text_range().start, same));
            }
        }
        for (init, start, same) in found {
            let edit = Edit { span: Span::new(init.text_range().start, start), replacement: String::new() };
            cx.report(
                init,
                "the declaration already gives the array type; the initializer alone says the same",
            )
            .fix(
                if same { Applicability::Safe } else { Applicability::Unsafe },
                "drop the array creation",
                vec![edit],
            )
            .emit();
        }
    }
}

/// The text without whitespace.
fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}
