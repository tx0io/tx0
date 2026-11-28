use tx0_cpp::kind::{BINARY_EXPR, GT, LT};

use crate::facts::Calls;
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Unlike most system calls, the `pthread_` functions and the `posix_` functions such as
/// `posix_fadvise` and `posix_memalign` return 0 or a positive error number, never -1. A test
/// with `< 0` is always false and misses every error.
pub(crate) struct PosixErrorComparedNegative(RuleInfo);

impl PosixErrorComparedNegative {
    pub(crate) fn new() -> Self {
        Self(info(
            "posix-error-compared-negative",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the result of a `pthread_` or `posix_` function is tested for a negative value, which these functions never return",
        ))
    }
}

impl Default for PosixErrorComparedNegative {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PosixErrorComparedNegative {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::prefixed(cx, &[b"pthread_", b"posix_"]);
        for call in calls {
            // `posix_openpt` returns a descriptor or -1, as system calls do.
            if call.name() == b"posix_openpt" {
                continue;
            }
            let mut node = call.node;
            while let Some(p) = node.parent().filter(|p| p.kind() == tx0_cpp::kind::PAREN_EXPR) {
                node = p;
            }
            let Some(parent) = node.parent().filter(|p| p.kind() == BINARY_EXPR) else { continue };
            let Some(op) = operation(parent) else { continue };
            let zero = |n: tx0_syntax::SyntaxNode<'_>| {
                unparen(n).kind() == tx0_cpp::kind::LITERAL && unparen(n).text() == b"0"
            };
            let negative = (op.op() == LT && op.left == node && zero(op.right))
                || (op.op() == GT && op.right == node && zero(op.left));
            if !negative {
                continue;
            }
            let name = String::from_utf8_lossy(call.name());
            cx.report(
                parent,
                format!("`{name}` returns 0 or a positive error number, never a negative value"),
            )
            .note("test the result with `!= 0`")
            .emit();
        }
    }
}
