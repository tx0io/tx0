use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ARG_LIST, BLOCK, DECORATOR, EXPR_STMT, FUNCTION_DEF, IDENT, LITERAL, NAME, PARAM, PARAMETERS, PASS_STMT,
    RAISE_STMT, RETURN_STMT, STRING_LIT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::defs::enclosing_class;
use crate::metrics::name_span;

use super::info;

/// A method that never reads `self` does not depend on the object it is called on; as a
/// function or `staticmethod` it says so, and can be called and tested without making an
/// instance. Not reported are methods with decorators, special methods, methods whose body
/// only raises, returns a constant or passes (which are often meant to be overridden), and
/// methods of classes with bases, which may override a method that uses the instance.
pub(crate) struct MethodCouldBeStatic(RuleInfo);

impl MethodCouldBeStatic {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-could-be-static",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a method never uses `self`, so it does not need an instance",
        ))
    }
}

impl Default for MethodCouldBeStatic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodCouldBeStatic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for function in cx.nodes_of(FUNCTION_DEF) {
            let Some(class) = enclosing_class(function) else { continue };
            if class.child(ARG_LIST).is_some_and(|a| a.children().next().is_some())
                || function.child(DECORATOR).is_some()
            {
                continue;
            }
            let Some(name) = function.child_token(IDENT) else { continue };
            if name.text().starts_with(b"__") {
                continue;
            }
            let Some(this) = function
                .child(PARAMETERS)
                .and_then(|p| p.children().next())
                .filter(|p| p.kind() == PARAM)
                .and_then(|p| p.child_token(IDENT))
            else {
                continue;
            };
            let Some(body) = function.child(BLOCK) else { continue };
            if stub_body(body) {
                continue;
            }
            let uses_self = body.descendants().any(|n| {
                (n.kind() == NAME && n.text() == this.text()) || (n.kind() == NAME && n.text() == b"super")
            });
            if uses_self {
                continue;
            }
            let span = name_span(function);
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report_span(
                span,
                crate::symbol(function),
                format!("`{text}` never uses its instance; it could be a function or `staticmethod`"),
            )
            .emit();
        }
    }
}

/// Whether a body only passes, raises, or returns a constant, after an optional docstring.
fn stub_body(body: SyntaxNode<'_>) -> bool {
    body.children().all(|s| {
        let kind = s.kind();
        kind == PASS_STMT
            || kind == RAISE_STMT
            || (kind == EXPR_STMT
                && s.first_child().is_some_and(|e| e.kind() == STRING_LIT || e.kind() == LITERAL))
            || (kind == RETURN_STMT
                && s.first_child().is_none_or(|v| v.kind() == LITERAL || v.kind() == STRING_LIT))
    })
}
