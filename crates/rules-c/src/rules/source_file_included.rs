use tx0_c::kind::{INCLUDE_DIRECTIVE, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `#include "parser.c"`: a source file included into another is compiled twice if the
/// build also compiles it on its own, which gives duplicate definitions, and its static
/// functions and variables leak into the including file. A header with declarations is
/// the usual way to share code. Some projects build one file from many on purpose.
pub(crate) struct SourceFileIncluded(RuleInfo);

impl SourceFileIncluded {
    pub(crate) fn new() -> Self {
        Self(info(
            "source-file-included",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a `.c` source file is included into another file",
        ))
    }
}

impl Default for SourceFileIncluded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SourceFileIncluded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INCLUDE_DIRECTIVE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for directive in cx.nodes_of(INCLUDE_DIRECTIVE) {
            let Some(path) = directive
                .child_tokens()
                .find(|t| t.kind() == STRING_LITERAL || t.kind() == tx0_c::kind::HEADER_NAME)
            else {
                continue;
            };
            let text = path.text();
            if text.len() < 4 || !text[..text.len() - 1].ends_with(b".c") {
                continue;
            }
            cx.report(directive, "a source file is included here")
                .note("share declarations through a header and compile the source file on its own")
                .emit();
        }
    }
}
