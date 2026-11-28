use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    DECLARATION, DECLARATION_LIST, FUNCTION_DEF, NAME, NAMESPACE_DEF, QUALIFIED_NAME, STATIC_KW,
};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// Everything in an unnamed namespace has internal linkage, so `static` adds nothing there.
/// The fix removes it.
pub(crate) struct StaticInAnonymousNamespace(RuleInfo);

impl StaticInAnonymousNamespace {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-in-anonymous-namespace",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a declaration in an unnamed namespace says `static`, which the namespace already implies",
        ))
    }
}

impl Default for StaticInAnonymousNamespace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticInAnonymousNamespace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("static") {
            return;
        }
        for namespace in cx.nodes_of(NAMESPACE_DEF) {
            if namespace.children().any(|c| c.kind() == NAME || c.kind() == QUALIFIED_NAME) {
                continue;
            }
            let Some(list) = namespace.child(DECLARATION_LIST) else { continue };
            for item in list.children().filter(|c| c.kind() == DECLARATION || c.kind() == FUNCTION_DEF) {
                let Some(keyword) =
                    item.child(tx0_cpp::kind::SPECIFIERS).and_then(|s| s.child_token(STATIC_KW))
                else {
                    continue;
                };
                let Some(next) = keyword.next_token() else { continue };
                cx.report(keyword.parent(), "`static` is implied inside an unnamed namespace")
                    .fix(
                        Applicability::Safe,
                        "remove `static`",
                        vec![Edit {
                            span: Span::new(keyword.text_range().start, next.text_range().start),
                            replacement: String::new(),
                        }],
                    )
                    .emit();
            }
        }
    }
}
