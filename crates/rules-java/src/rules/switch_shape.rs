use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_java::kind::{
    DEFAULT_KW, LITERAL, NULL_KW, RECORD_PATTERN, SWITCH_BLOCK, SWITCH_GROUP, SWITCH_LABEL, SWITCH_RULE,
    SWITCH_STMT, TYPE_PATTERN,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// Three shapes of `switch` statement that read worse than they need to: one without a
/// `default` label, where a value nobody thought of passes silently; one whose `default`
/// is not the last label, where readers look for it at the end; and one with fewer than
/// three labels, which an `if` says more directly.
///
/// The `default` check applies only to `switch` statements: switch expressions must cover
/// every value anyway, and so must statements whose labels are patterns or `null`.
pub(crate) struct SwitchShape(RuleInfo);

impl SwitchShape {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-shape",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `switch` statement lacks a `default`, has it before other labels, or has fewer than three labels",
        ))
    }
}

impl Default for SwitchShape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchShape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(SWITCH_STMT) {
            let Some(block) = stmt.child(SWITCH_BLOCK) else { continue };
            let labels: Vec<SyntaxNode<'_>> = block
                .children()
                .filter(|c| c.kind() == SWITCH_GROUP || c.kind() == SWITCH_RULE)
                .flat_map(|c| c.children().filter(|l| l.kind() == SWITCH_LABEL))
                .collect();
            let default = labels.iter().position(|l| l.child_tokens().any(|t| t.kind() == DEFAULT_KW));
            let patterns = labels.iter().any(|l| {
                l.children().any(|c| {
                    c.kind() == TYPE_PATTERN
                        || c.kind() == RECORD_PATTERN
                        || (c.kind() == LITERAL && c.first_token().is_some_and(|t| t.kind() == NULL_KW))
                })
            });
            let message = match default {
                None if labels.len() >= 3 && !patterns => "this `switch` has no `default` label",
                Some(i) if i + 1 < labels.len() => "the `default` label is not the last one",
                _ if labels.len() < 3 => "this `switch` has fewer than three labels; an `if` is clearer",
                _ => continue,
            };
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(Span::new(range.start, range.end), crate::symbol(stmt), message).emit();
        }
    }
}
