use tx0_c::kind::{LITERAL, STRING_CONCAT, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;

/// `printf("what??!")`: `??` followed by `=`, `/`, `'`, `(`, `)`, `!`, `<`, `>` or `-` is a
/// trigraph, which compilers in the ISO modes before C23 replace with another character
/// before anything else, so the string reads `what|`. Writing `?\?` keeps both question
/// marks in every mode.
pub(crate) struct TrigraphInString(RuleInfo);

impl TrigraphInString {
    pub(crate) fn new() -> Self {
        Self(info(
            "trigraph-in-string",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a string holds a trigraph, which some compilers replace with another character",
        ))
    }
}

impl Default for TrigraphInString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrigraphInString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [LITERAL, STRING_CONCAT] {
            for node in cx.nodes_of(kind) {
                for token in node.child_tokens().filter(|t| t.kind() == STRING_LITERAL) {
                    let text = token.text();
                    if let Some(at) = text
                        .windows(3)
                        .position(|w| w[0] == b'?' && w[1] == b'?' && b"=/'()!<>-".contains(&w[2]))
                    {
                        let start = token.text_range().start + u32::try_from(at).unwrap_or(0);
                        found.push((Span::new(start, start + 3), node));
                    }
                }
            }
        }
        for (span, node) in found {
            cx.report_span(
                span,
                crate::symbol(node),
                "this is a trigraph, which ISO modes before C23 replace",
            )
            .note("write `?\\?` to keep both question marks")
            .emit();
        }
    }
}
