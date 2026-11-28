use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, AUG_ASSIGN_STMT, BLOCK, DEL_STMT, FOR_STMT, NAME, SUBSCRIPT_EXPR, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule};

use crate::api::only_argument;

use super::info;

/// `for i, x in enumerate(xs): use(xs[i])` looks up the item the loop variable already holds;
/// using `x` is shorter and works for any iterable. Loops that assign to `xs[i]` are left
/// alone.
pub(crate) struct EnumerateIndexLookup(RuleInfo);

impl EnumerateIndexLookup {
    pub(crate) fn new() -> Self {
        Self(info(
            "enumerate-index-lookup",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a loop over `enumerate(xs)` indexes `xs[i]` again, where the loop already gives the item",
        ))
    }
}

impl Default for EnumerateIndexLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumerateIndexLookup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("enumerate(") {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT) {
            let mut parts = stmt.children();
            let (Some(target), Some(iterable)) = (parts.next(), parts.next()) else { continue };
            if target.kind() != TUPLE_EXPR || crate::api::callee_last(iterable) != Some(b"enumerate") {
                continue;
            }
            let names: Vec<_> = target.children().collect();
            let [index, _item] = names.as_slice() else { continue };
            let Some(sequence) = only_argument(iterable).filter(|s| s.kind() == NAME) else { continue };
            if index.kind() != NAME {
                continue;
            }
            let Some(block) = stmt.child(BLOCK) else { continue };
            for subscript in block.descendants().filter(|n| n.kind() == SUBSCRIPT_EXPR) {
                let mut c = subscript.children();
                let matches = c.next().is_some_and(|b| b.kind() == NAME && b.text() == sequence.text())
                    && c.next().is_some_and(|k| k.kind() == NAME && k.text() == index.text());
                let written = subscript.parent().is_some_and(|p| {
                    (p.kind() == ASSIGN_STMT && p.children().last() != Some(subscript))
                        || p.kind() == AUG_ASSIGN_STMT
                        || p.kind() == DEL_STMT
                });
                if matches && !written {
                    cx.report(subscript, "the loop already gives this item").emit();
                    break;
                }
            }
        }
    }
}
