use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, FOR_STMT, NAME, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::only_argument;

use super::info;

/// `for i in range(len(xs)): use(xs[i])` counts by hand what `for x in xs` does, and works only
/// for sequences. When the index is needed too, `enumerate(xs)` gives both.
pub(crate) struct RangeLenLoop(RuleInfo);

impl RangeLenLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "range-len-loop",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a loop runs over `range(len(xs))` and uses the index only to read `xs[i]`, where iterating `xs` gives the items",
        ))
    }
}

impl Default for RangeLenLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RangeLenLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("range(len(") {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT) {
            let mut parts = stmt.children();
            let (Some(target), Some(iterable)) = (parts.next(), parts.next()) else { continue };
            if target.kind() != NAME || crate::api::callee_last(iterable) != Some(b"range") {
                continue;
            }
            let Some(len) = only_argument(iterable).filter(|a| crate::api::callee_last(*a) == Some(b"len"))
            else {
                continue;
            };
            let Some(sequence) = only_argument(len).filter(|s| s.kind() == NAME) else { continue };
            let Some(block) = stmt.child(BLOCK) else { continue };
            let uses: Vec<_> =
                block.descendants().filter(|n| n.kind() == NAME && n.text() == target.text()).collect();
            let only_reads = !uses.is_empty()
                && uses.iter().all(|n| {
                    n.parent().is_some_and(|p| {
                        p.kind() == SUBSCRIPT_EXPR
                            && p.children().nth(1) == Some(*n)
                            && p.first_child().is_some_and(|b| b.text() == sequence.text())
                            && !p.parent().is_some_and(|g| {
                                g.kind() == tx0_python::kind::ASSIGN_STMT && g.children().last() != Some(p)
                            })
                    })
                });
            if only_reads {
                cx.report(iterable, "the index only reads items; iterate the sequence directly").emit();
            }
        }
    }
}
