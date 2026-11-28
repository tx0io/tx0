use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{may_vary, one_line, same_tokens};

/// `sprintf(buf, "%s/%s", buf, name)`: the destination is also an argument, so the
/// function reads from memory it is overwriting, which the C standard leaves undefined; the
/// result differs between libraries. A second buffer, or appending at `buf + strlen(buf)`,
/// is safe.
pub(crate) struct SprintfReadsDestination(RuleInfo);

impl SprintfReadsDestination {
    pub(crate) fn new() -> Self {
        Self(info(
            "sprintf-reads-destination",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`sprintf` reads from the buffer it writes to",
        ))
    }
}

impl Default for SprintfReadsDestination {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SprintfReadsDestination {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["sprintf", "snprintf"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"sprintf", b"snprintf"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let first_value = if call.name() == b"sprintf" { 2 } else { 3 };
            let Some(destination) = args.first().copied() else { continue };
            if may_vary(destination) {
                continue;
            }
            let Some(read) = args.iter().skip(first_value).find(|a| same_tokens(**a, destination)) else {
                continue;
            };
            if !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            let buffer = one_line(cx, destination);
            cx.report(*read, format!("`{name}` reads `{buffer}` while writing to it"))
                .note("the result is undefined when the buffers overlap; format into another buffer")
                .emit();
        }
    }
}
