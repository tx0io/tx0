use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{SWITCH_BLOCK, SWITCH_GROUP, SWITCH_LABEL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::completes;

/// A `case` whose statements can complete normally runs on into the statements of the next
/// `case`: without a `break`, `return`, `throw` or `continue` at its end, a value matched
/// by the first label also runs the code meant for the second. When that is meant, a
/// comment before the next label says so.
///
/// Reported are groups of statements that certainly complete normally and are followed by
/// another group, unless a comment on a line of its own comes right before the next label.
pub(crate) struct SwitchFallthrough(RuleInfo);

impl SwitchFallthrough {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-fallthrough",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `case` runs on into the next one without a comment saying it is meant",
        ))
    }
}

impl Default for SwitchFallthrough {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchFallthrough {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_BLOCK])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(SWITCH_BLOCK) {
            let groups: Vec<SyntaxNode<'_>> = block.children().filter(|g| g.kind() == SWITCH_GROUP).collect();
            for pair in groups.windows(2) {
                let (group, next) = (pair[0], pair[1]);
                let statements: Vec<SyntaxNode<'_>> =
                    group.children().filter(|s| s.kind() != SWITCH_LABEL).collect();
                if statements.is_empty() || !falls_through(&statements) || commented(next) {
                    continue;
                }
                let Some(last) = statements.last() else { continue };
                cx.report(*last, "this `case` runs on into the next one")
                    .label(next.first_child().unwrap_or(next), "the next `case`")
                    .note("end it with `break`, or say in a comment before the next label that this is meant")
                    .emit();
            }
        }
    }
}

/// Whether a list of statements certainly completes normally.
fn falls_through(statements: &[SyntaxNode<'_>]) -> bool {
    statements.iter().all(|s| completes(*s) == Some(true))
}

/// Whether a comment comes right before a group's first label.
fn commented(group: SyntaxNode<'_>) -> bool {
    group.first_token().is_some_and(crate::decl::own_line_comment)
}
