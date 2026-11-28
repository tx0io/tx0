use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, NAME, TYPE_NAME, TYPE_PARAM, TYPE_PARAMS};
use tx0_rule::{Context, Rule};

use super::info;

/// `func Keys[K comparable, V any](m map[K]int) []K`: `V` appears nowhere, so callers must
/// name a type for it that changes nothing, and inference cannot find one. The parameter is
/// left over from an earlier signature or was meant somewhere.
///
/// Reported are type parameters of functions with a body that is not empty, when the
/// signature and the body never mention them.
pub(crate) struct UnusedTypeParameter(RuleInfo);

impl UnusedTypeParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-type-parameter",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function declares a type parameter that it never uses",
        ))
    }
}

impl Default for UnusedTypeParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedTypeParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("func ") || !cx.text().contains('[') {
            return;
        }
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(params) = function.child(TYPE_PARAMS) else { continue };
            // An empty function such as `func comparable[T comparable]() {}` is a check
            // for the compiler.
            if function.child(tx0_go::kind::BLOCK).is_none_or(|b| b.children().next().is_none()) {
                continue;
            }
            for param in params.children().filter(|p| p.kind() == TYPE_PARAM) {
                for name in param.child_tokens().filter(|t| t.kind() == IDENT) {
                    if name.text() == b"_" {
                        continue;
                    }
                    let used = function.descendants().any(|n| {
                        (n.kind() == TYPE_NAME
                            && n.child_token(IDENT).is_some_and(|t| t.text() == name.text()))
                            || (n.kind() == NAME && n.text() == name.text())
                    });
                    if !used {
                        let range = name.text_range();
                        cx.report_span(
                            tx0_diagnostics::Span::new(range.start, range.end),
                            crate::symbol(function),
                            format!(
                                "the type parameter `{}` is never used",
                                String::from_utf8_lossy(name.text())
                            ),
                        )
                        .emit();
                    }
                }
            }
        }
    }
}
