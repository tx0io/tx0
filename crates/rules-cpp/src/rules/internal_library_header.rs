use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{HEADER_NAME, INCLUDE_DIRECTIVE};
use tx0_rule::{Context, Rule};

use super::info;

/// Headers under `bits/` are internal to GCC's standard library: they are not portable to other
/// implementations and `<bits/stdc++.h>` pulls in the whole library, which slows every build.
/// The standard headers, as `<vector>` and `<string>`, are the interface.
pub(crate) struct InternalLibraryHeader(RuleInfo);

impl InternalLibraryHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "internal-library-header",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a file includes a header from the `bits/` directory of a standard library implementation, as `<bits/stdc++.h>`",
        ))
    }
}

impl Default for InternalLibraryHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InternalLibraryHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("<bits/") {
            return;
        }
        for include in cx.nodes_of(INCLUDE_DIRECTIVE) {
            let Some(header) = include.child_token(HEADER_NAME) else { continue };
            if !header.text().starts_with(b"<bits/") {
                continue;
            }
            let written = String::from_utf8_lossy(header.text());
            cx.report(include, format!("`{written}` is internal to one standard library implementation"))
                .note("include the standard headers the file uses")
                .emit();
        }
    }
}
