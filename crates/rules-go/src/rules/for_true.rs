use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{FOR_KW, FOR_STMT, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::unparen;

/// `for true { ... }`: a `for` without a condition loops until something leaves it, so
/// the constant condition only adds a word to read.
///
/// Reported are loops whose only clause is the predeclared `true`. The fix removes it,
/// which keeps what the loop does, so it is safe.
pub(crate) struct ForTrue(RuleInfo);

impl ForTrue {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-true",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a loop has the condition `true`, which it needs not",
        ))
    }
}

impl Default for ForTrue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForTrue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(condition) = stmt.first_child() else { continue };
            let inner = unparen(condition);
            if inner.kind() != NAME || scopes.resolve(inner) != Target::Builtin("true") {
                continue;
            }
            let Some(keyword) = stmt.child_token(FOR_KW) else { continue };
            let span = Span::new(keyword.text_range().end, condition.text_range().end);
            cx.report(condition, "`for true` loops just like `for` without a condition")
                .fix(
                    Applicability::Safe,
                    "remove the condition",
                    vec![Edit { span, replacement: String::new() }],
                )
                .emit();
        }
    }
}
