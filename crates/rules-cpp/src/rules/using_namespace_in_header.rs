use tx0_cpp::kind::{DECLARATION_LIST, TRANSLATION_UNIT, USING_DIRECTIVE};

use crate::cxx::{is_header, text};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A `using namespace` directive at namespace scope in a header applies to every file that
/// includes the header, where it can make names ambiguous or change which overload is called.
/// Inside a function, or in a source file, it stays local. Namespaces of literals, as
/// `std::literals`, are left alone.
pub(crate) struct UsingNamespaceInHeader(RuleInfo);

impl UsingNamespaceInHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "using-namespace-in-header",
            Tier::Recommended,
            Level::Warning,
            &["smell", "maintainability"],
            "a header says `using namespace` outside any function, which brings the names into every file that includes it",
        ))
    }
}

impl Default for UsingNamespaceInHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UsingNamespaceInHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !is_header(cx) {
            return;
        }
        for directive in cx.nodes_of(USING_DIRECTIVE) {
            let at_namespace = directive
                .parent()
                .is_some_and(|p| p.kind() == TRANSLATION_UNIT || p.kind() == DECLARATION_LIST);
            let Some(name) = directive.children().last() else { continue };
            let named = text(cx, name);
            if !at_namespace || named.contains("literals") {
                continue;
            }
            cx.report(
                directive,
                format!("`using namespace {named}` in a header applies to every file that includes it"),
            )
            .note("qualify the names, or move the directive into the functions that use it")
            .emit();
        }
    }
}
