use tx0_c::kind::EXPR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `scanf("%d", &n);` as a statement: `scanf`, `fscanf` and `sscanf` return how many
/// values they stored, and on input that does not match, the variables keep whatever they
/// held before, often nothing assigned at all. Without the count the code goes on with
/// them.
///
/// The call must be a whole expression statement; a cast to `void` says the result is
/// ignored on purpose.
pub(crate) struct ScanfResultIgnored(RuleInfo);

impl ScanfResultIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "scanf-result-ignored",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-252"],
            "the count that `scanf`, `fscanf` or `sscanf` returns is ignored, so a failed match goes unnoticed",
        ))
    }
}

impl Default for ScanfResultIgnored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ScanfResultIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["scanf", "fscanf", "sscanf"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"scanf", b"fscanf", b"sscanf"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            if call.node.parent().is_none_or(|p| p.kind() != EXPR_STMT) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.callee, format!("the number of values `{name}` stored is ignored"))
                .note("on input that does not match, the variables keep their old values")
                .emit();
        }
    }
}
