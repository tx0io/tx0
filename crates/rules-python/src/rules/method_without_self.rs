use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::defs::{Params, class_of, decorators, name};

/// `def reset():` in a class body: calling a method through an instance passes the
/// instance as the first argument, and through the class in a `classmethod` the class.
/// A method without any parameter that can take it raises `TypeError` on every such call.
/// `@staticmethod` is what makes a function in a class take no instance.
///
/// Methods with any decorator are left alone, since a decorator can change how the
/// function is called. The rule is in the recommended tier because a class can also be
/// used as a namespace whose functions are only ever called through the class.
pub(crate) struct MethodWithoutSelf(RuleInfo);

impl MethodWithoutSelf {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-without-self",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a method has no parameter to receive the instance or class",
        ))
    }
}

impl Default for MethodWithoutSelf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodWithoutSelf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            if class_of(def).is_none() || decorators(def).next().is_some() {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            if !params.positional.is_empty() || params.star.is_some() {
                continue;
            }
            let shown = String::from_utf8_lossy(name(def).unwrap_or(b"")).into_owned();
            let range =
                def.child_token(IDENT).map_or_else(|| def.text_range(), tx0_syntax::SyntaxToken::text_range);
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(def),
                format!(
                    "the method `{shown}` has no parameter for the instance, so calling it raises `TypeError`"
                ),
            )
            .note("add `self`, or mark the function `@staticmethod`")
            .emit();
        }
    }
}
