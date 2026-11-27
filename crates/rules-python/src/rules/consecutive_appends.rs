use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, CALL_EXPR, EXPR_STMT, MODULE};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::calls::{method_call, only_argument};
use crate::syntax::same_tokens;

use super::info;

/// `items.append(a)` followed by `items.append(b)` and more calls on the same list can be
/// one `items.extend((a, b))`, or part of the display that made the list. Reported is the
/// first of three or more consecutive statements that each call `append` on the same name or
/// attribute with one argument.
pub(crate) struct ConsecutiveAppends(RuleInfo);

impl ConsecutiveAppends {
    pub(crate) fn new() -> Self {
        Self(info(
            "consecutive-appends",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "several `append` calls on the same list follow each other, where one `extend` or a display does the same",
        ))
    }
}

impl Default for ConsecutiveAppends {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsecutiveAppends {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for list in std::iter::once(cx.tree().root()).chain(cx.nodes_of(BLOCK)) {
            if list.kind() != MODULE && list.kind() != BLOCK {
                continue;
            }
            let stmts: Vec<SyntaxNode<'_>> = list.children().collect();
            let mut at = 0;
            while at < stmts.len() {
                let Some(receiver) = append_receiver(stmts[at]) else {
                    at += 1;
                    continue;
                };
                let run = stmts[at..]
                    .iter()
                    .take_while(|s| append_receiver(**s).is_some_and(|r| same_tokens(r, receiver)))
                    .count();
                if run >= 3 {
                    let text = crate::syntax::one_line(cx, receiver);
                    cx.report(
                        stmts[at],
                        format!("{run} `append` calls on `{text}` in a row; one `extend` does the same"),
                    )
                    .emit();
                }
                at += run;
            }
        }
    }
}

/// The receiver of an `x.append(item)` statement.
fn append_receiver(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let call = stmt.first_child().filter(|c| stmt.kind() == EXPR_STMT && c.kind() == CALL_EXPR)?;
    let (receiver, name) = method_call(call)?;
    (name == b"append" && only_argument(call).is_some()).then_some(receiver)
}
