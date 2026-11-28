use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, EXPR_STMT, FOR_STMT, NAME};
use tx0_rule::{Context, Rule};

use crate::api::{method_call, only_argument};

use super::info;

/// `for x in xs: out.append(x)` and `for x in xs: seen.add(x)` move items one at a time through
/// Python code; `out.extend(xs)` and `seen.update(xs)` do the same in one call.
pub(crate) struct LoopCopiesItems(RuleInfo);

impl LoopCopiesItems {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-copies-items",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a loop only appends or adds each item of an iterable to a collection, which `extend` or `update` does in one call",
        ))
    }
}

impl Default for LoopCopiesItems {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopCopiesItems {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".append(") && !cx.text().contains(".add(") {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT) {
            let mut parts = stmt.children();
            let Some(target) = parts.next().filter(|t| t.kind() == NAME) else { continue };
            if stmt.children().count() != 3 {
                continue;
            }
            let Some(block) = stmt.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            let [only] = statements.as_slice() else { continue };
            let Some(call) = only.first_child().filter(|_| only.kind() == EXPR_STMT) else { continue };
            let Some((receiver, method)) = method_call(call) else { continue };
            let replacement = match method {
                b"append" => "extend",
                b"add" => "update",
                _ => continue,
            };
            let item = only_argument(call).is_some_and(|a| a.kind() == NAME && a.text() == target.text());
            let uses_target = receiver
                .descendants()
                .chain(std::iter::once(receiver))
                .any(|n| n.kind() == NAME && n.text() == target.text());
            if item && !uses_target {
                cx.report(call, format!("one `{replacement}` call does what this loop does item by item"))
                    .emit();
            }
        }
    }
}
