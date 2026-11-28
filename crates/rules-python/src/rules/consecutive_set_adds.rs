use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use crate::api::{method_call, only_argument};
use crate::syntax::same_tokens;

use super::info;

/// A run of `s.add(a)`, `s.add(b)`, `s.add(c)` repeats the receiver for every element;
/// `s.update((a, b, c))` adds them in one call.
pub(crate) struct ConsecutiveSetAdds(RuleInfo);

impl ConsecutiveSetAdds {
    pub(crate) fn new() -> Self {
        Self(info(
            "consecutive-set-adds",
            Tier::Strict,
            Level::Note,
            &["style"],
            "several `add` calls on the same set follow each other, where one `update` or a display does the same",
        ))
    }
}

impl Default for ConsecutiveSetAdds {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsecutiveSetAdds {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".add(") {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some((receiver, b"add")) = stmt.first_child().and_then(method_call) else { continue };
            if stmt.first_child().and_then(only_argument).is_none() {
                continue;
            }
            let previous = stmt.parent().and_then(|p| {
                let siblings: Vec<_> = p.children().collect();
                let at = siblings.iter().position(|s| *s == stmt)?;
                at.checked_sub(1).map(|i| siblings[i])
            });
            let continues = previous.is_some_and(|p| {
                p.kind() == EXPR_STMT
                    && p.first_child()
                        .and_then(method_call)
                        .is_some_and(|(r, m)| m == b"add" && same_tokens(r, receiver))
            });
            if continues {
                continue;
            }
            let following = stmt
                .parent()
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .skip_while(|s| *s != stmt)
                .skip(1)
                .take_while(|s| {
                    s.kind() == EXPR_STMT
                        && s.first_child()
                            .and_then(method_call)
                            .is_some_and(|(r, m)| m == b"add" && same_tokens(r, receiver))
                })
                .count();
            if following >= 2 {
                cx.report(stmt, format!("{} `add` calls in a row can be one `update`", following + 1)).emit();
            }
        }
    }
}
