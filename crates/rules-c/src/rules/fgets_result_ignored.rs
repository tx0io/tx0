use tx0_c::kind::EXPR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `fgets(line, sizeof line, f);` without looking at the result: at the end of the file
/// or on an error the buffer is left unchanged or indeterminate, and the code goes on with
/// the previous line or garbage.
pub(crate) struct FgetsResultIgnored(RuleInfo);

impl FgetsResultIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "fgets-result-ignored",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-252"],
            "`fgets` is called as a statement, so an error or the end of the file leaves the buffer as it was",
        ))
    }
}

impl Default for FgetsResultIgnored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FgetsResultIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"fgets", b"fgetws"]) {
            if call.node.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.node,
                format!("the result of `{name}` is not checked, so the end of the file goes unnoticed"),
            )
            .emit();
        }
    }
}
