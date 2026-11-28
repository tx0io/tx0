use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, FOR_STMT, NAME, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{Args, method_call};

use super::info;

/// `for k, v in d.items()` builds a pair for every entry; when the body never uses `v`,
/// `for k in d` says the same, and when it never uses `k`, `for v in d.values()` does.
pub(crate) struct ItemsPartUnused(RuleInfo);

impl ItemsPartUnused {
    pub(crate) fn new() -> Self {
        Self(info(
            "items-part-unused",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a loop over `dict.items()` uses only the keys or only the values",
        ))
    }
}

impl Default for ItemsPartUnused {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ItemsPartUnused {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".items()") {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT) {
            let mut parts = stmt.children();
            let (Some(target), Some(iterable)) = (parts.next(), parts.next()) else { continue };
            if target.kind() != TUPLE_EXPR || !matches!(method_call(iterable), Some((_, b"items"))) {
                continue;
            }
            if !Args::of(iterable).is_some_and(|a| a.positional.is_empty() && a.keywords.is_empty()) {
                continue;
            }
            let names: Vec<_> = target.children().collect();
            let [key, value] = names.as_slice() else { continue };
            if key.kind() != NAME || value.kind() != NAME {
                continue;
            }
            let Some(block) = stmt.child(BLOCK) else { continue };
            let used = |n: &[u8]| {
                block.descendants().any(|d| d.kind() == NAME && d.text() == n)
                    || stmt
                        .children()
                        .skip(3)
                        .any(|c| c.descendants().any(|d| d.kind() == NAME && d.text() == n))
            };
            let message = match (
                used(key.text()) || key.text().starts_with(b"_"),
                used(value.text()) || value.text().starts_with(b"_"),
            ) {
                (true, false) => "the values are never used; iterate the dict itself",
                (false, true) => "the keys are never used; iterate `.values()`",
                _ => continue,
            };
            cx.report(iterable, message).emit();
        }
    }
}
