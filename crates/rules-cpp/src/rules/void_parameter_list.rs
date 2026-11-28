use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{LINKAGE_SPEC, PARAM, PARAM_LIST, VOID_KW};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// In C, `f(void)` declares a function without parameters and `f()` one with unspecified
/// parameters; in C++ both mean no parameters. Headers ending in `.h`, which C may read too, and
/// code inside `extern "C"` are left alone. The fix removes `void`.
pub(crate) struct VoidParameterList(RuleInfo);

impl VoidParameterList {
    pub(crate) fn new() -> Self {
        Self(info(
            "void-parameter-list",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a parameter list is written `(void)`, which in C++ means the same as `()`",
        ))
    }
}

impl Default for VoidParameterList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VoidParameterList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::cxx::shared_with_c(cx) || !cx.text().contains("(void)") {
            return;
        }
        for list in cx.nodes_of(PARAM_LIST) {
            let params: Vec<_> = list.children().collect();
            let [param] = params.as_slice() else { continue };
            let only_void = param.kind() == PARAM
                && param.children().count() == 1
                && param.child(tx0_cpp::kind::SPECIFIERS).is_some_and(|s| {
                    s.children().next().is_none()
                        && s.child_tokens().map(tx0_syntax::SyntaxToken::kind).eq([VOID_KW])
                });
            if !only_void || list.ancestors().any(|a| a.kind() == LINKAGE_SPEC) {
                continue;
            }
            let range = param.text_range();
            cx.report(*param, "`(void)` means the same as `()` in C++")
                .fix(
                    Applicability::Safe,
                    "remove `void`",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: String::new() }],
                )
                .emit();
        }
    }
}
