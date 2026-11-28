use tx0_c::kind::{ASSIGN_EXPR, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant, function_of};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `n = strtol(s, &end, 10); if (errno == ERANGE)`: the conversion functions set `errno` on
/// failure but never clear it, so a value left from an earlier call is mistaken for an
/// error of this one. `errno = 0;` before the call makes the test mean something.
///
/// The function must test `errno` after the call and assign it zero nowhere before the
/// call.
pub(crate) struct ErrnoNotCleared(RuleInfo);

impl ErrnoNotCleared {
    pub(crate) fn new() -> Self {
        Self(info(
            "errno-not-cleared",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`errno` is tested after a conversion function without being set to zero before the call",
        ))
    }
}

impl Default for ErrnoNotCleared {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrnoNotCleared {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if scopes.mentions(b"errno") {
            return;
        }
        let names: [&[u8]; 9] = [
            b"strtol",
            b"strtoul",
            b"strtoll",
            b"strtoull",
            b"strtod",
            b"strtof",
            b"strtold",
            b"strtoimax",
            b"strtoumax",
        ];
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let start = call.node.text_range().start;
            let mut cleared = false;
            let mut tested = false;
            for node in function.descendants() {
                if node.kind() == ASSIGN_EXPR {
                    let target = node.first_child().map(unparen);
                    if target.is_some_and(|t| t.kind() == NAME_REF && t.text() == b"errno")
                        && node.children().nth(1).and_then(constant) == Some(0)
                        && node.text_range().start < start
                    {
                        cleared = true;
                    }
                } else if node.kind() == NAME_REF
                    && node.text() == b"errno"
                    && node.text_range().start > start
                {
                    let assigned = node
                        .parent()
                        .is_some_and(|p| p.kind() == ASSIGN_EXPR && p.first_child() == Some(node));
                    tested |= !assigned;
                }
            }
            if cleared || !tested || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.callee, format!("`errno` is tested after `{name}` but not cleared before it"))
                .note("set `errno = 0;` right before the call")
                .emit();
        }
    }
}
