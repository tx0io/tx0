use tx0_c::kind::TYPE_KEYWORDS;
use tx0_c::kind::{RETURN_STMT, SPECIFIERS, VOID_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{Derived, derivations};

/// `void reset(struct s *p) { ... return p->count; }`: the standard does not allow a
/// value after `return` in a function returning `void`; compilers reject it or drop the
/// value, and either the return type or the statement is wrong.
///
/// A call, a cast, a conditional or a comma expression may have type `void`, which GNU C
/// accepts after `return`, and is left alone.
pub(crate) struct ReturnValueInVoidFunction(RuleInfo);

impl ReturnValueInVoidFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-value-in-void-function",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function declared to return `void` returns a value",
        ))
    }
}

impl Default for ReturnValueInVoidFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnValueInVoidFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(RETURN_STMT).filter(|r| r.first_child().is_some()).collect();
        for stmt in found {
            let Some(function) = crate::facts::function_of(stmt) else { continue };
            let Some(specifiers) = function.child(SPECIFIERS) else { continue };
            let types: Vec<_> =
                specifiers.child_tokens().filter(|t| TYPE_KEYWORDS.contains(t.kind())).collect();
            if types.len() != 1 || types[0].kind() != VOID_KW || specifiers.children().next().is_some() {
                continue;
            }
            let Some(declarator) =
                function.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
            else {
                continue;
            };
            if derivations(declarator).is_none_or(|d| d != [Derived::Function]) {
                continue;
            }
            if crate::syntax::recovered(stmt) || crate::syntax::has_directive(stmt) {
                continue;
            }
            let Some(value) = stmt.first_child() else { continue };
            let inner = crate::syntax::unparen(value);
            if [
                tx0_c::kind::CALL_EXPR,
                tx0_c::kind::CAST_EXPR,
                tx0_c::kind::CONDITIONAL_EXPR,
                tx0_c::kind::BINARY_EXPR,
            ]
            .contains(&inner.kind())
            {
                continue;
            }
            cx.report(value, "this function returns `void` but this `return` gives a value").emit();
        }
    }
}
