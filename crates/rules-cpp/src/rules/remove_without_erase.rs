use tx0_cpp::kind::EXPR_STMT;

use crate::cxx::std_calls;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::remove(v.begin(), v.end(), x);` moves the kept elements to the front and returns where
/// they end; the container keeps its size and the elements after that point are left in an
/// unspecified state. The result goes to `erase`: `v.erase(std::remove(...), v.end())`, or
/// `std::erase(v, x)` since C++20.
pub(crate) struct RemoveWithoutErase(RuleInfo);

impl RemoveWithoutErase {
    pub(crate) fn new() -> Self {
        Self(info(
            "remove-without-erase",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`std::remove`, `std::remove_if` or `std::unique` is called for its effect, which leaves the container's size unchanged",
        ))
    }
}

impl Default for RemoveWithoutErase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemoveWithoutErase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (call, name) in std_calls(cx, &["remove", "remove_if", "unique"]) {
            let statement = call.call.parent().is_some_and(|p| p.kind() == EXPR_STMT);
            // `std::remove("path")` from <cstdio> deletes a file.
            let needed = if name == "unique" { 2 } else { 3 };
            if !statement || call.arguments().is_none_or(|a| a.len() < needed) {
                continue;
            }
            cx.report(
                call.call,
                format!("the result of `std::{name}` is dropped and the container keeps its size"),
            )
            .note("pass the result to `erase`, as in `v.erase(std::remove(v.begin(), v.end(), x), v.end())`")
            .emit();
        }
    }
}
