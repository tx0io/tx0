use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ELSE_KW, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use crate::syntax::{has_name, may_vary, one_line, same_tokens};

/// In `if (a) ... else if (a) ...` the second branch can never run: the first one takes every
/// case it would. Usually the second condition was meant to test something else. Conditions
/// with calls or other effects are left alone.
pub(crate) struct DuplicateCondition(RuleInfo);

impl DuplicateCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition of an `if`/`else if` chain repeats an earlier one",
        ))
    }
}

impl Default for DuplicateCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.parent().is_some_and(|p| p.kind() == IF_STMT) {
                continue;
            }
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            let mut current = Some(stmt);
            while let Some(s) = current {
                let Some(cond) = s.children().find(|c| c.kind() != SyntaxKind::ERROR) else { break };
                if !may_vary(cond) && has_name(cond) {
                    if let Some(first) = seen.iter().find(|c| same_tokens(**c, cond)) {
                        let shown = one_line(cx, cond);
                        let first = *first;
                        cx.report(cond, format!("the condition `{shown}` was already tested above"))
                            .label(first, "first tested here")
                            .note("this branch never runs; another condition was probably meant")
                            .emit();
                    }
                    seen.push(cond);
                }
                current =
                    s.children().filter(|c| c.kind() == IF_STMT).last().filter(|c| is_else_branch(s, *c));
            }
        }
    }
}

/// Whether `inner` is the statement after `else` of `outer`.
fn is_else_branch(outer: SyntaxNode<'_>, inner: SyntaxNode<'_>) -> bool {
    outer.child_tokens().any(|t| t.kind() == ELSE_KW && t.text_range().end <= inner.text_range().start)
}
