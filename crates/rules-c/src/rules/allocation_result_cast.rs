use tx0_c::kind::CAST_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `int *p = (int *)malloc(n * sizeof *p);`: in C a `void *` converts to any object
/// pointer by itself, so the cast repeats the type, has to change with it, and in old
/// code hid a missing `#include <stdlib.h>`.
pub(crate) struct AllocationResultCast(RuleInfo);

impl AllocationResultCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "allocation-result-cast",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the result of `malloc`, `calloc` or `realloc` is cast, which C does not need",
        ))
    }
}

impl Default for AllocationResultCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AllocationResultCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"malloc", b"calloc", b"realloc"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let mut node = call.node;
            while let Some(p) = node.parent().filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR) {
                node = p;
            }
            let Some(cast) = node.parent().filter(|p| p.kind() == CAST_EXPR) else { continue };
            if crate::syntax::recovered(cast)
                || crate::syntax::in_macro_use(cast, |n| super::known_function(&scopes, n))
            {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(cast, format!("the result of `{name}` is cast, which C does not need")).emit();
        }
    }
}
