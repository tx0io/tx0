use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, OVERRIDE_KW, RETURN_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{body, enclosing_body, has_modifier, is_null, name};

use super::info;

/// Callers of `ToString` expect a string: string interpolation, `string.Concat` and loggers
/// handle `null` in different ways, and code that calls a method on the result throws. An
/// empty string, or the type's name, gives callers something to work with.
pub(crate) struct ToStringReturnsNull(RuleInfo);

impl ToStringReturnsNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "to-string-returns-null",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an override of `ToString` returns `null`",
        ))
    }
}

impl Default for ToStringReturnsNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ToStringReturnsNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["ToString"]) {
            return;
        }
        for decl in cx.nodes_of(METHOD_DECL) {
            if name(decl) != Some(b"ToString") || !has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let Some(code) = body(decl) else { continue };
            if is_null(code) {
                cx.report(code, "`ToString` returns `null`").emit();
                continue;
            }
            for ret in code.descendants().filter(|n| n.kind() == RETURN_STMT) {
                if enclosing_body(ret).is_some_and(|b| b.id() == decl.id())
                    && ret.first_child().is_some_and(is_null)
                {
                    cx.report(ret, "`ToString` returns `null`").emit();
                }
            }
        }
    }
}
