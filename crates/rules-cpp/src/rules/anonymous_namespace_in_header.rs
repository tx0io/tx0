use tx0_cpp::kind::{DECLARATION_LIST, NAME, NAMESPACE_DEF, QUALIFIED_NAME};

use crate::cxx::is_header;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// An unnamed namespace gives its contents internal linkage in each translation unit. In a
/// header, every file that includes it gets its own copy of the functions and variables,
/// which wastes space and makes mutable state silently per file.
pub(crate) struct AnonymousNamespaceInHeader(RuleInfo);

impl AnonymousNamespaceInHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "anonymous-namespace-in-header",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a header has an unnamed namespace, which gives every file that includes it a copy of its contents",
        ))
    }
}

impl Default for AnonymousNamespaceInHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AnonymousNamespaceInHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !is_header(cx) {
            return;
        }
        for namespace in cx.nodes_of(NAMESPACE_DEF) {
            let named = namespace.children().any(|c| c.kind() == NAME || c.kind() == QUALIFIED_NAME);
            if named || namespace.child(DECLARATION_LIST).is_none() {
                continue;
            }
            let Some(keyword) = namespace.first_token() else { continue };
            cx.report(
                keyword.parent(),
                "this unnamed namespace in a header is copied into every file that includes it",
            )
            .note("use a named namespace, such as `detail`, for helpers of a header")
            .emit();
        }
    }
}
