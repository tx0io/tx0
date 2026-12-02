use tx0_c::kind::{BINARY_EXPR, MINUS, PLUS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::type_of;

/// `free(p + 1)`: only a pointer that the allocator returned can be given back, and one
/// that points into the middle of a block corrupts the heap.
///
/// A difference is left alone: allocators that keep a header before each block free
/// `h - 1` on purpose. The argument must be a sum whose left operand the file declares as a
/// pointer, and the function the C library's `free`.
pub(crate) struct FreePointerOffset(RuleInfo);

impl FreePointerOffset {
    pub(crate) fn new() -> Self {
        Self(info(
            "free-pointer-offset",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-761"],
            "`free` is given a pointer computed by adding to or subtracting from another pointer",
        ))
    }
}

impl Default for FreePointerOffset {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FreePointerOffset {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["free"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"free") {
            return;
        }
        for call in Calls::named(cx, &[b"free"]) {
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            let Some(op) = operation(arg).filter(|_| arg.kind() == BINARY_EXPR) else { continue };
            // `free(h - 1)`: an allocator that keeps a header before each block gives back
            // the start of the block this way, on purpose
            if op.op() != PLUS {
                continue;
            }
            if !type_of(&scopes, op.left).is_some_and(|t| t.is_pointer()) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(arg, "`free` is given a pointer into the middle of a block")
                .note("only a pointer that `malloc`, `calloc` or `realloc` returned can be freed")
                .emit();
        }
    }
}
