use tx0_c::kind::{BINARY_EXPR, EQ2, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `if (strcmp(a, b) == 1)`: the comparison functions return a negative number, zero or a
/// positive number, of any size, and many libraries return the difference of the first
/// bytes that differ. Testing for exactly 1 or -1 misses most results; `> 0` or `< 0`
/// says what is meant.
pub(crate) struct ComparisonResultAsOne(RuleInfo);

impl ComparisonResultAsOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-result-as-one",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of `strcmp` or `memcmp` is compared with 1 or -1, though only its sign is defined",
        ))
    }
}

impl Default for ComparisonResultAsOne {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComparisonResultAsOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 5] = [b"strcmp", b"strncmp", b"strcasecmp", b"strncasecmp", b"memcmp"];
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let mut place = call.node;
            while let Some(parent) = place.parent().filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR) {
                place = parent;
            }
            let Some(comparison) = place.parent().filter(|p| p.kind() == BINARY_EXPR) else { continue };
            let Some(op) = operation(comparison).filter(|o| o.op() == EQ2 || o.op() == NEQ) else { continue };
            let other = if unparen(op.left) == call.node { op.right } else { op.left };
            let Some(value) = constant(other).filter(|v| *v == 1 || *v == -1) else { continue };
            if !as_written(&scopes, comparison) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            let instead = if value > 0 { "> 0" } else { "< 0" };
            cx.report(
                comparison,
                format!("`{name}` may return any positive or negative number, not just {value}"),
            )
            .note(format!("compare with `{instead}`"))
            .emit();
        }
    }
}
