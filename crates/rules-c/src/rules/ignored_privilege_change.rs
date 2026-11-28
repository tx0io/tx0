use tx0_c::kind::EXPR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `setuid(uid);` as a statement of its own: if the call fails, the program goes on with
/// the privileges it meant to give up. The result must be checked, and the program stop
/// when it is not zero.
pub(crate) struct IgnoredPrivilegeChange(RuleInfo);

impl IgnoredPrivilegeChange {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-privilege-change",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-252"],
            "the result of a call that drops privileges is ignored, so a failure leaves them in place",
        ))
    }
}

impl Default for IgnoredPrivilegeChange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredPrivilegeChange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 9] = [
            b"setuid",
            b"setgid",
            b"seteuid",
            b"setegid",
            b"setreuid",
            b"setregid",
            b"setresuid",
            b"setresgid",
            b"setgroups",
        ];
        for call in Calls::named(cx, &names) {
            if call.node.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.node, format!("the result of `{name}` is ignored"))
                .note("if it fails, the program keeps its privileges; check the result and stop on failure")
                .emit();
        }
    }
}
