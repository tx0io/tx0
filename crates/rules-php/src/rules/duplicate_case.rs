use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CASE_CLAUSE, CASE_KW, FAT_ARROW, MATCH_ARM, MATCH_EXPR, SWITCH_BODY};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{may_vary, same_tokens_any_case, snippet};

/// `case 'a': ... case 'a':` and `match ($x) { 1 => ..., 1 => ... }`: a value listed twice
/// in one `switch` or `match` can only reach the first of its arms; the second is dead,
/// and usually stands for a value that was meant instead.
pub(crate) struct DuplicateCase(RuleInfo);

impl DuplicateCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-case",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a switch or match lists the same value twice",
        ))
    }
}

fn report_duplicates(cx: &mut Context<'_>, values: &[SyntaxNode<'_>]) {
    for (i, later) in values.iter().enumerate() {
        if may_vary(*later) {
            continue;
        }
        if let Some(first) = values[..i].iter().find(|v| same_tokens_any_case(**v, *later)) {
            let text = snippet(*later);
            cx.report(*later, format!("`{text}` is listed twice"))
                .label(*first, "first listed here")
                .note("only the first arm with a value can be reached")
                .emit();
        }
    }
}

impl Rule for DuplicateCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for body in cx.nodes_of(SWITCH_BODY) {
            let values: Vec<_> = body
                .children()
                .filter(|c| c.kind() == CASE_CLAUSE && c.first_token().is_some_and(|t| t.kind() == CASE_KW))
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .collect();
            report_duplicates(cx, &values);
        }
        for expr in cx.nodes_of(MATCH_EXPR) {
            let mut values = Vec::new();
            for arm in expr.children().filter(|c| c.kind() == MATCH_ARM) {
                let Some(arrow) = arm.child_token(FAT_ARROW) else { continue };
                let end = arrow.text_range().start;
                values.extend(arm.children().filter(|c| c.text_range().end <= end));
            }
            report_duplicates(cx, &values);
        }
    }
}
