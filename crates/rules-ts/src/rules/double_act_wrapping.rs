use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{AWAIT_EXPR, BLOCK, CALL_EXPR, EXPR_STMT};

use super::info;
use crate::syntax::{arguments, callee, unparen};

/// `render`, `fireEvent` and the user event helpers of Testing Library run inside `act`
/// themselves. Wrapping them again adds noise and can hide warnings about updates that
/// really happen outside `act`.
///
/// Reported are `act` calls whose callback consists only of calls of `render`,
/// `fireEvent`, `userEvent`, `user` or `screen` methods, in files that import Testing
/// Library.
pub(crate) struct DoubleActWrapping(RuleInfo);

impl DoubleActWrapping {
    pub(crate) fn new() -> Self {
        Self(info(
            "double-act-wrapping",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a Testing Library call is wrapped in `act`, which Testing Library does already",
        ))
    }
}

impl Default for DoubleActWrapping {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleActWrapping {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@testing-library") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee(call).is_none_or(|c| c.text() != b"act") {
                continue;
            }
            let Some(callback) =
                arguments(call).first().map(|a| unparen(*a)).filter(|f| super::react::is_plain_function(*f))
            else {
                continue;
            };
            let expressions: Vec<_> = match callback.child(BLOCK) {
                Some(block) => {
                    let statements: Vec<_> = block.children().collect();
                    if statements.iter().any(|s| s.kind() != EXPR_STMT) {
                        continue;
                    }
                    statements.iter().filter_map(|s| s.first_child()).collect()
                }
                None => callback.children().last().into_iter().collect(),
            };
            let library = !expressions.is_empty()
                && expressions.iter().all(|e| {
                    let e = unparen(*e);
                    let e = if e.kind() == AWAIT_EXPR { e.first_child().map_or(e, unparen) } else { e };
                    e.kind() == CALL_EXPR
                        && callee(e).is_some_and(|c| {
                            let text = c.text();
                            text == b"render"
                                || text.starts_with(b"fireEvent")
                                || text.starts_with(b"userEvent.")
                                || text.starts_with(b"user.")
                                || text.starts_with(b"screen.")
                        })
                });
            if library {
                cx.report(callee(call).unwrap_or(call), "Testing Library wraps this call in `act` already")
                    .emit();
            }
        }
    }
}
