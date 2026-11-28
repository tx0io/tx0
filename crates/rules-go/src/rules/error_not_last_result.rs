use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, PARAM_DECL, RESULT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, Target};

/// `func load() (error, *Config)`: by a convention that the standard library and tools
/// follow, an error is the last result. Callers write `cfg, err := load()` out of habit
/// and then test the wrong value.
///
/// Reported is a function or method declaration with more than one result, one of which
/// is the predeclared `error` while the last one is not.
pub(crate) struct ErrorNotLastResult(RuleInfo);

impl ErrorNotLastResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-not-last-result",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function returns an error before its other results",
        ))
    }
}

impl Default for ErrorNotLastResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorNotLastResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("error,") {
            return;
        }
        let scopes = Scopes::of(cx);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(result) = function.child(RESULT) else { continue };
            let mut types = Vec::new();
            for decl in result.children().filter(|d| d.kind() == PARAM_DECL) {
                let names = decl.child_tokens().filter(|t| t.kind() == tx0_go::kind::IDENT).count().max(1);
                let Some(ty) = decl.children().last() else { continue };
                types.extend(std::iter::repeat_n(ty, names));
            }
            let is_error = |ty: &tx0_syntax::SyntaxNode<'_>| {
                ty.kind() == tx0_go::kind::TYPE_NAME
                    && ty.text() == b"error"
                    && scopes.resolve_type_name(*ty) == Target::Builtin("error")
            };
            if types.len() > 1
                && !types.last().is_some_and(is_error)
                && let Some(first) = types.iter().find(|t| is_error(t))
            {
                cx.report(*first, "the error is not the last result").note("return the error last").emit();
            }
        }
    }
}
