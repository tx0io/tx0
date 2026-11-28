use tx0_c::kind::EXPR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{Call, may_vary, same_tokens};

/// `memset(key, 0, len); free(key);`: the cleared memory is never read again, so the
/// compiler may remove the `memset` as a dead store and the secret stays on the heap.
/// `explicit_bzero` or `memset_s` are kept.
pub(crate) struct ErasedBeforeFree(RuleInfo);

impl ErasedBeforeFree {
    pub(crate) fn new() -> Self {
        Self(info(
            "erased-before-free",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-14"],
            "memory is cleared with `memset` right before it is freed, which the compiler may drop",
        ))
    }
}

impl Default for ErasedBeforeFree {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErasedBeforeFree {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["memset", "bzero"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"free") {
            return;
        }
        for call in Calls::named(cx, &[b"memset", b"bzero"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(stmt) = call.node.parent().filter(|p| p.kind() == EXPR_STMT) else { continue };
            let Some(args) = call.arguments() else { continue };
            let Some(buffer) = args.first().copied() else { continue };
            let zero =
                call.name() == b"bzero" || args.get(1).is_some_and(|v| crate::facts::constant(*v) == Some(0));
            if !zero || may_vary(buffer) {
                continue;
            }
            let Some(next) = stmt.next_sibling().filter(|n| n.kind() == EXPR_STMT) else { continue };
            let Some(free) = next.first_child().and_then(Call::of).filter(|c| c.name() == b"free") else {
                continue;
            };
            let freed = free.arguments().is_some_and(|a| a.len() == 1 && same_tokens(a[0], buffer));
            if !freed || !as_written(&scopes, stmt) || !as_written(&scopes, next) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.callee,
                format!("the compiler may remove this `{name}`, since the memory is freed right after"),
            )
            .note("use `explicit_bzero` or `memset_s` to clear secrets")
            .emit();
        }
    }
}
