use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The `printf` family trusts the format string about the number and types of the arguments;
/// a mismatch is undefined behaviour. Streams and `std::format` check the arguments' types.
pub(crate) struct PrintfStyleOutput(RuleInfo);

impl PrintfStyleOutput {
    pub(crate) fn new() -> Self {
        Self(info(
            "printf-style-output",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "text is formatted with `printf` or a relative, whose arguments the compiler does not match against the format",
        ))
    }
}

impl Default for PrintfStyleOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrintfStyleOutput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(
            cx,
            &[
                b"printf",
                b"fprintf",
                b"sprintf",
                b"snprintf",
                b"vprintf",
                b"vfprintf",
                b"vsprintf",
                b"vsnprintf",
            ],
        );
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            if !super::library_function(&scopes, call.name()) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name());
            cx.report(call.node, format!("`{name}` formats without type checks"))
                .note("use a stream or `std::format`")
                .emit();
        }
    }
}
