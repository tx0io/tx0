use tx0_c::kind::{BINARY_EXPR, CALL_EXPR, LITERAL, PLUS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use crate::syntax::{Call, operation, unparen};

/// `malloc(strlen(s + 1))`: the `+ 1` meant to make room for the terminating zero is
/// inside the call, so it skips the first character instead and the block is two bytes
/// short of the copy. `strlen(s) + 1` was meant.
///
/// The size of `malloc`, `calloc` or `realloc` must hold a call of the C library's
/// `strlen` whose argument adds a literal to a string.
pub(crate) struct StrlenOffsetAllocation(RuleInfo);

impl StrlenOffsetAllocation {
    pub(crate) fn new() -> Self {
        Self(info(
            "strlen-offset-allocation",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-131"],
            "the size of an allocation adds to the string given to `strlen` instead of to its length",
        ))
    }
}

impl Default for StrlenOffsetAllocation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrlenOffsetAllocation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["malloc", "calloc", "realloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"strlen") {
            return;
        }
        for call in Calls::named(cx, &[b"malloc", b"calloc", b"realloc"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            for inner in call.args.descendants().filter(|n| n.kind() == CALL_EXPR).filter_map(Call::of) {
                if inner.name() != b"strlen" {
                    continue;
                }
                let Some(args) = inner.arguments() else { continue };
                let [arg] = args.as_slice() else { continue };
                let arg = unparen(*arg);
                let Some(op) = operation(arg).filter(|o| arg.kind() == BINARY_EXPR && o.op() == PLUS) else {
                    continue;
                };
                if op.right.kind() != LITERAL || constant(op.right).is_none_or(|v| v <= 0) {
                    continue;
                }
                if !as_written(&scopes, call.node) {
                    continue;
                }
                let added = cx.text_of(op.right).to_owned();
                cx.report(arg, format!("`+ {added}` is added to the string, not to its length"))
                    .note("`strlen(s) + 1` makes room for the terminating zero; `strlen(s + 1)` is one shorter than `strlen(s)`")
                    .emit();
            }
        }
    }
}
