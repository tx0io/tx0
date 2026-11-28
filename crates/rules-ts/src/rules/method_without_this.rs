use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{
    ABSTRACT_KW, ARROW_FUNCTION, BLOCK, CLASS_BODY, DECORATOR, EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE, METHOD,
    OVERRIDE_KW, STATIC_KW, SUPER_KW, THIS_KW,
};

use super::{info, shape};
use crate::syntax::member_name_token;

/// A method that never uses `this` does not depend on its instance; callers still need one
/// to reach it. A function of its own, or a static method, says that it works on its
/// arguments alone and can be used and tested without an object.
///
/// Reported are non-static methods with a body that mention neither `this` nor `super`,
/// directly or in arrow functions, which share them. Methods of classes that extend or
/// implement something, overriding or decorated methods, and abstract ones are left alone,
/// since their signature is dictated from elsewhere.
pub(crate) struct MethodWithoutThis(RuleInfo);

impl MethodWithoutThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-without-this",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class method never uses `this`, so it does not need an instance",
        ))
    }
}

impl Default for MethodWithoutThis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodWithoutThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD) {
            let Some(body) = method.child(BLOCK) else { continue };
            let Some(class) =
                method.parent().filter(|p| p.kind() == CLASS_BODY).and_then(tx0_syntax::SyntaxNode::parent)
            else {
                continue;
            };
            if class.child(EXTENDS_CLAUSE).is_some() || class.child(IMPLEMENTS_CLAUSE).is_some() {
                continue;
            }
            if method.child(DECORATOR).is_some()
                || method.child_tokens().any(|t| [STATIC_KW, OVERRIDE_KW, ABSTRACT_KW].contains(&t.kind()))
            {
                continue;
            }
            let mut uses = false;
            shape::walk(body, &|n| shape::is_function(n) && n.kind() != ARROW_FUNCTION, &mut |n| {
                if !uses && (!shape::is_function(n) || n.kind() == ARROW_FUNCTION) {
                    uses = n.child_tokens().any(|t| t.kind() == THIS_KW || t.kind() == SUPER_KW);
                }
            });
            uses = uses || body.child_tokens().any(|t| t.kind() == THIS_KW);
            if uses {
                continue;
            }
            let Some(name) = member_name_token(method) else { continue };
            let message = format!(
                "`{}` never uses `this`; it can be a function or a static method",
                String::from_utf8_lossy(name.text())
            );
            cx.report_span(shape::span_of(name), crate::symbol(method), message).emit();
        }
    }
}
