use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `strcmp(name, "") == 0` calls a function to find out whether `name[0]` is `'\0'`, which
/// the test `name[0] == '\0'` says directly.
pub(crate) struct CompareWithEmptyString(RuleInfo);

impl CompareWithEmptyString {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-with-empty-string",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a string is compared with `\"\"` through `strcmp`, where testing its first character says the same",
        ))
    }
}

impl Default for CompareWithEmptyString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareWithEmptyString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"strcmp"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            if args.len() != 2 || !args.iter().any(|a| literal_string(*a).is_some_and(|s| s.is_empty())) {
                continue;
            }
            cx.report(call.node, "`strcmp` with `\"\"` tests only the first character").emit();
        }
    }
}
