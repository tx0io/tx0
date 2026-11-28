use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, LITERAL, METHOD_DECL, NAME, NULL_KW, RETURN_STMT};

use crate::decl;
use crate::syntax::unparen;

/// A method whose body is `return 42;` is a constant written as a method. Unless it is
/// meant to be overridden, a `static final` field says the same and can be inlined.
///
/// Reported is a method of a class without supertypes, not abstract, not marked
/// `@Override` and with no parameters, whose body is only a `return` of a literal other
/// than `null`.
pub(crate) struct MethodReturnsConstant(RuleInfo);

impl MethodReturnsConstant {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-only-body",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method only returns a literal, which a constant would state without a call",
        ))
    }
}

impl Default for MethodReturnsConstant {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodReturnsConstant {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(owner) = decl::owner_type(method).filter(|o| o.kind() == CLASS_DECL) else { continue };
            if !super::local_types::stands_alone(owner)
                || decl::annotations(method).next().is_some()
                || !decl::parameters(method).is_empty()
            {
                continue;
            }
            let Some(body) = decl::body(method) else { continue };
            let mut statements = body.children();
            let (Some(only), None) = (statements.next(), statements.next()) else { continue };
            let literal =
                only.first_child().filter(|_| only.kind() == RETURN_STMT).map(unparen).is_some_and(|v| {
                    v.kind() == LITERAL && v.first_token().is_none_or(|t| t.kind() != NULL_KW)
                });
            if literal {
                found.push(method);
            }
        }
        for method in found {
            cx.report(method.child(NAME).unwrap_or(method), "this method only returns a constant").emit();
        }
    }
}
