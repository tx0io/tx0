use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DEFAULT_KW, SWITCH_BLOCK, SWITCH_GROUP, SWITCH_LABEL, SWITCH_RULE, SWITCH_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// Three shapes of a `switch` statement that make it harder to read than it needs to be:
///
/// - no `default` case, so values that no case names pass silently, and a reader cannot
///   tell whether that is intended;
/// - a `default` case before other cases, where a reader expects it last;
/// - fewer than three cases in all, which an `if` says more directly.
///
/// A `switch` whose cases use patterns or `null` may be exhaustive without `default`, and
/// is not reported for the missing case.
pub(crate) struct SwitchShape(RuleInfo);

impl SwitchShape {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-shape",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `switch` statement has no `default`, has it before other cases, or has very few cases",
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

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for switch in cx.nodes_of(SWITCH_STMT) {
            let Some(block) = switch.child(SWITCH_BLOCK) else { continue };
            let labels: Vec<SyntaxNode<'_>> = block
                .children()
                .filter(|c| c.kind() == SWITCH_GROUP || c.kind() == SWITCH_RULE)
                .filter_map(|c| c.child(SWITCH_LABEL))
                .collect();
            if labels.is_empty() {
                continue;
            }
            let is_default = |l: &SyntaxNode<'_>| l.child_token(DEFAULT_KW).is_some();
            let default_at = labels.iter().position(is_default);
            let patterns = labels.iter().any(|l| {
                l.children().any(|c| {
                    [tx0_java::kind::TYPE_PATTERN, tx0_java::kind::RECORD_PATTERN].contains(&c.kind())
                        || (c.kind() == tx0_java::kind::LITERAL
                            && c.first_token().is_some_and(|t| t.kind() == tx0_java::kind::NULL_KW))
                })
            });
            let message = match default_at {
                None if !patterns => "this `switch` has no `default` case",
                Some(i) if i + 1 < labels.len() => "the `default` case of this `switch` is not the last",
                _ if labels.len() < 3 => "this `switch` has fewer than three cases",
                _ => continue,
            };
            found.push((switch, message));
        }
        for (switch, message) in found {
            let Some(keyword) = switch.first_token() else { continue };
            let range = keyword.text_range();
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            cx.report_span(span, crate::symbol(switch), message).emit();
        }
    }
}
