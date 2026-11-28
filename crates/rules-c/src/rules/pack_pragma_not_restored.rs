use tx0_c::kind::PRAGMA_DIRECTIVE;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#pragma pack(1)` in a header without `#pragma pack()` or a matching `pop` at its end:
/// every struct declared after the include, in headers of other libraries too, gets the
/// new packing, and code compiled with and without the header disagrees on layouts.
pub(crate) struct PackPragmaNotRestored(RuleInfo);

impl PackPragmaNotRestored {
    pub(crate) fn new() -> Self {
        Self(info(
            "pack-pragma-not-restored",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a header changes the packing of structs with `#pragma pack` and does not restore it",
        ))
    }
}

impl Default for PackPragmaNotRestored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PackPragmaNotRestored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "h") {
            return;
        }
        let mut open: Vec<tx0_syntax::SyntaxNode<'_>> = Vec::new();
        let mut changed: Option<tx0_syntax::SyntaxNode<'_>> = None;
        for pragma in cx.nodes_of(PRAGMA_DIRECTIVE) {
            let text: String = cx.text_of(pragma).chars().filter(|c| !c.is_whitespace()).collect();
            let Some(rest) = text.strip_prefix("#pragmapack(") else { continue };
            if rest.starts_with("push") {
                open.push(pragma);
            } else if rest.starts_with("pop") {
                open.pop();
            } else if rest.starts_with(')') {
                changed = None;
            } else if open.is_empty() {
                changed = Some(pragma);
            }
        }
        for pragma in open.into_iter().chain(changed) {
            cx.report(pragma, "this packing is not restored before the end of the header").emit();
        }
    }
}
