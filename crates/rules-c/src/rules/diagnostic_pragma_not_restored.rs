use tx0_c::kind::PRAGMA_DIRECTIVE;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#pragma GCC diagnostic ignored "-Wsign-compare"` in a header without a `push` before
/// and a `pop` after: the warning stays off for the rest of every file that includes the
/// header, hiding problems in code that never asked for it.
pub(crate) struct DiagnosticPragmaNotRestored(RuleInfo);

impl DiagnosticPragmaNotRestored {
    pub(crate) fn new() -> Self {
        Self(info(
            "diagnostic-pragma-not-restored",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a header turns a compiler warning off with a pragma and does not restore it",
        ))
    }
}

impl Default for DiagnosticPragmaNotRestored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiagnosticPragmaNotRestored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "h") {
            return;
        }
        let mut depth = 0usize;
        let mut found = Vec::new();
        for pragma in cx.nodes_of(PRAGMA_DIRECTIVE) {
            let text: String = cx.text_of(pragma).split_whitespace().collect::<Vec<_>>().join(" ");
            let diagnostic = text.contains(" diagnostic ") || text.contains("warning(");
            if !diagnostic {
                continue;
            }
            if text.ends_with(" push") || text.contains("warning(push") {
                depth += 1;
            } else if text.ends_with(" pop") || text.contains("warning(pop") {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && (text.contains(" ignored ") || text.contains("disable")) {
                found.push(pragma);
            }
        }
        for pragma in found {
            cx.report(pragma, "this warning stays off for every file that includes the header").emit();
        }
    }
}
