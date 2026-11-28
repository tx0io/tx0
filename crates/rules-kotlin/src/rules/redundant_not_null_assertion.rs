use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Edit;
use tx0_diagnostics::Span;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `"text"!!`, `this!!` or `name!!` for a `val name: String` asserts what the type already
/// says. The assertion is noise, and it suggests to readers that the value could be null.
///
/// A value counts as never null when it is a literal, a string, a lambda, an object expression,
/// a constructor call, or a `val` or parameter whose declared type, or literal initializer,
/// admits no null. Type parameters are left out, since they may stand for a nullable type.
pub(crate) struct RedundantNotNullAssertion(RuleInfo);

impl RedundantNotNullAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-not-null-assertion",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`!!` is applied to a value that can never be null",
        ))
    }
}

impl Default for RedundantNotNullAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantNotNullAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(POSTFIX_EXPR) {
            let Some(bang) = node.last_token().filter(|t| t.kind() == BANG2) else { continue };
            let Some(operand) = node.first_child() else { continue };
            if !never_null(&scopes, operand) {
                continue;
            }
            let range = bang.text_range();
            cx.report(node, format!("`{}` can never be null, so `!!` does nothing", one_line(operand)))
                .fix(
                    Applicability::Safe,
                    "remove `!!`",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: String::new() }],
                )
                .emit();
        }
    }
}
