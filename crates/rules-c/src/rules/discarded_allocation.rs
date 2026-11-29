use tx0_c::kind::EXPR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `malloc(n);` or `fopen(path, "r");` as a statement of its own: the memory or the file
/// is allocated and its only handle thrown away, so it can never be freed or closed. For
/// `realloc`, the block may also have moved, leaving the old pointer invalid.
///
/// Only the C library's functions count: a file that declares one of them, or defines a
/// macro of the name, is left alone.
pub(crate) struct DiscardedAllocation(RuleInfo);

impl DiscardedAllocation {
    pub(crate) fn new() -> Self {
        Self(info(
            "discarded-allocation",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-401"],
            "the result of a function that allocates is discarded, so it can never be released",
        ))
    }
}

impl Default for DiscardedAllocation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiscardedAllocation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 7] =
            [b"malloc", b"calloc", b"realloc", b"strdup", b"strndup", b"fopen", b"aligned_alloc"];
        for call in Calls::named(cx, &names) {
            if call.node.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            let what = if call.name() == b"fopen" {
                "the file can never be closed"
            } else {
                "the memory can never be freed"
            };
            cx.report(call.node, format!("the result of `{name}` is discarded, so {what}")).emit();
        }
    }
}
