use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{INCLUDE_DIRECTIVE, STRING_LITERAL};
use tx0_rule::{Context, Rule};

use super::info;

/// Including a `.cpp` file compiles its definitions into the including file; if the included
/// file is also compiled on its own, every non-inline definition exists twice and the link
/// fails or, with `static`, the program holds two copies. Shared declarations belong in a
/// header.
pub(crate) struct SourceFileIncluded(RuleInfo);

impl SourceFileIncluded {
    pub(crate) fn new() -> Self {
        Self(info(
            "source-file-included",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a source file is included with `#include`, as `\"parser.cpp\"`",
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

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("#include") {
            return;
        }
        for include in cx.nodes_of(INCLUDE_DIRECTIVE) {
            let Some(path) = include.child_token(STRING_LITERAL) else { continue };
            let text = path.text();
            let source =
                [b".cpp\"".as_slice(), b".cc\"", b".cxx\"", b".c++\""].iter().any(|e| text.ends_with(e));
            if !source {
                continue;
            }
            let written = String::from_utf8_lossy(text);
            cx.report(include, format!("the source file {written} is included"))
                .note("move what other files need into a header")
                .emit();
        }
    }
}
