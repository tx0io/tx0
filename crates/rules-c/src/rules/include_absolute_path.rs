use tx0_c::kind::{HEADER_NAME, INCLUDE_DIRECTIVE, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#include "/home/build/project/config.h"`: an absolute path ties the code to one
/// machine's layout; include paths given to the compiler say where headers are.
pub(crate) struct IncludeAbsolutePath(RuleInfo);

impl IncludeAbsolutePath {
    pub(crate) fn new() -> Self {
        Self(info(
            "include-absolute-path",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an `#include` names a header by an absolute path",
        ))
    }
}

impl Default for IncludeAbsolutePath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncludeAbsolutePath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(INCLUDE_DIRECTIVE).collect();
        for directive in found {
            let Some(name) =
                directive.child_tokens().find(|t| t.kind() == HEADER_NAME || t.kind() == STRING_LITERAL)
            else {
                continue;
            };
            let text = name.text();
            let inner = text.get(1..text.len().saturating_sub(1)).unwrap_or(&[]);
            let drive = inner.len() > 2
                && inner[0].is_ascii_alphabetic()
                && inner[1] == b':'
                && (inner[2] == b'/' || inner[2] == b'\\');
            if !(inner.starts_with(b"/") || drive) {
                continue;
            }
            cx.report(directive, "this header is named by an absolute path").emit();
        }
    }
}
