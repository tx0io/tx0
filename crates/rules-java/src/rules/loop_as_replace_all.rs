use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, EXPR_STMT, FOR_STMT};

use crate::syntax::{Call, operation, unparen};

/// `for (int i = 0; i < list.size(); i++) list.set(i, f(list.get(i)));` manages an index to
/// transform every element. `list.replaceAll(x -> f(x))` says it in one call.
///
/// Reported is a counting `for` loop whose body is only `set(i, ...)` on the list whose
/// `size()` bounds the loop.
pub(crate) struct LoopAsReplaceAll(RuleInfo);

impl LoopAsReplaceAll {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-as-replace-all",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a loop replaces each element of a list by index, which `List.replaceAll` does with a function",
        ))
    }
}

impl Default for LoopAsReplaceAll {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopAsReplaceAll {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(body) = stmt.children().last() else { continue };
            let only = if body.kind() == BLOCK {
                let mut items = body.children();
                match (items.next(), items.next()) {
                    (Some(s), None) => s,
                    _ => continue,
                }
            } else {
                body
            };
            let Some(set) = only.first_child().filter(|_| only.kind() == EXPR_STMT).and_then(Call::of) else {
                continue;
            };
            if !set.named("set") || set.arg_count() != 2 {
                continue;
            }
            let Some(list) = set.receiver.map(unparen) else { continue };
            let bounded = stmt.children().filter_map(operation).any(|op| {
                op.operator == "<"
                    && Call::of(unparen(op.right)).is_some_and(|c| {
                        c.named("size") && c.receiver.is_some_and(|r| unparen(r).text() == list.text())
                    })
            });
            if bounded {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "`List.replaceAll` transforms every element without an index",
            );
        }
    }
}
