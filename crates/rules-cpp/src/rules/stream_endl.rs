use tx0_cpp::kind::QUALIFIED_NAME;

use crate::cxx::std_name;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::endl` writes `'\n'` and then flushes the stream; writing many lines this way turns
/// buffered output into one system call per line. `'\n'` ends the line, and an explicit
/// `std::flush` flushes where it matters.
pub(crate) struct StreamEndl(RuleInfo);

impl StreamEndl {
    pub(crate) fn new() -> Self {
        Self(info(
            "stream-endl",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "`std::endl` ends a line in a stream and also flushes it, which is slow when done for every line",
        ))
    }
}

impl Default for StreamEndl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StreamEndl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("endl") {
            return;
        }
        for name in cx.nodes_of(QUALIFIED_NAME) {
            if std_name(cx, name, &["endl"]).is_none() {
                continue;
            }
            cx.report(name, "`std::endl` flushes the stream after the line")
                .note("write `'\\n'`, and flush explicitly where output must appear at once")
                .emit();
        }
    }
}
