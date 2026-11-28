use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DECLARATOR, EQ, LET_KW, NAME, VAR_DECL};

use super::info;
use crate::scope::Scopes;

/// `let x = undefined;` spells out what `let x;` does anyway: a variable declared without
/// a value starts as `undefined`.
///
/// Declarations with `let` are reported when the value is the global `undefined`, not a
/// local variable of that name. A `var` is left alone: in a loop, `var x;` keeps the value
/// of the previous iteration where `var x = undefined;` resets it. The fix removes the
/// initializer; it is safe in JavaScript and unsafe in TypeScript, where a declaration
/// without a value can make the compiler report a use before assignment.
pub(crate) struct UndefinedInitializer(RuleInfo);

impl UndefinedInitializer {
    pub(crate) fn new() -> Self {
        Self(info(
            "undefined-initializer",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable is declared with `undefined` as its initial value",
        ))
    }
}

impl Default for UndefinedInitializer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndefinedInitializer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let applicability = if cx.tree().language().name == "javascript" {
            Applicability::Safe
        } else {
            Applicability::Unsafe
        };
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(decl) = declarator.parent().filter(|d| d.kind() == VAR_DECL) else { continue };
            if decl.child_token(LET_KW).is_none() {
                continue;
            }
            if declarator.first_child().is_none_or(|n| n.kind() != NAME) {
                continue;
            }
            let Some(eq) = declarator.child_token(EQ) else { continue };
            let Some(value) = declarator.children().last() else { continue };
            if scopes.global(value) != Some("undefined") {
                continue;
            }
            let previous = eq.prev_token().map_or(eq.text_range().start, |t| t.text_range().end);
            let edit = Edit { span: Span::new(previous, value.text_range().end), replacement: String::new() };
            cx.report(value, "a variable starts as `undefined` without an initializer")
                .fix(applicability, "remove the initializer", vec![edit])
                .emit();
        }
    }
}
