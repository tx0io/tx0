use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ASSIGN_EXPR, FOREACH_STMT, PAREN_EXPR, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls};

/// `$sorted = sort($items);`: the sorting functions sort the array they are given in place
/// and return `true`, so their result is not the sorted array. Assigning, returning or
/// iterating it uses a boolean where an array was meant.
pub(crate) struct SortResultUsed(RuleInfo);

impl SortResultUsed {
    pub(crate) fn new() -> Self {
        Self(info(
            "sort-result-used",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the boolean result of an in-place sort is used as if it were the sorted array",
        ))
    }
}

const IN_PLACE: [&str; 13] = [
    "sort",
    "rsort",
    "usort",
    "uasort",
    "uksort",
    "asort",
    "arsort",
    "ksort",
    "krsort",
    "natsort",
    "natcasesort",
    "shuffle",
    "array_multisort",
];

impl Rule for SortResultUsed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx).filter(|c| IN_PLACE.contains(&c.name())).collect();
        for call in found {
            let mut node = call.node;
            while let Some(p) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
                node = p;
            }
            let Some(parent) = node.parent() else { continue };
            let how = match parent.kind() {
                ASSIGN_EXPR if parent.first_child() != Some(node) => "assigned",
                RETURN_STMT => "returned",
                FOREACH_STMT if parent.first_child() == Some(node) => "iterated",
                _ => continue,
            };
            let name = call.name().to_owned();
            cx.report(call.node, format!("the result of `{name}` is {how}, but it is a boolean"))
                .note(format!("`{name}` sorts its argument in place and returns `true`"))
                .emit();
        }
    }
}
