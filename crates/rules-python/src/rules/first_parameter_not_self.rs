use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{FUNCTION_DEF, IDENT, PARAM, PARAMETERS, STAR_PARAM};
use tx0_rule::{Context, Rule};

use crate::naming::{decorator_names, enclosing_class, is_metaclass};

use super::info;

/// Python passes the instance as the first argument of a method, whatever its name; every
/// reader and tool expects it to be called `self`. Not checked are static methods, class
/// methods and the methods Python makes class methods on its own (`__new__`,
/// `__init_subclass__`, `__class_getitem__`), methods of metaclasses, whose first parameter
/// is a class, methods with other decorators, which may change what is passed, and methods
/// whose first parameter is `*args`. Stubs are not checked, since they copy the code they
/// describe.
pub(crate) struct FirstParameterNotSelf(RuleInfo);

impl FirstParameterNotSelf {
    pub(crate) fn new() -> Self {
        Self(info(
            "first-parameter-not-self",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method's first parameter, which receives the instance, is not named `self`",
        ))
    }
}

impl Default for FirstParameterNotSelf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FirstParameterNotSelf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        for function in cx.nodes_of(FUNCTION_DEF) {
            let Some(class) = enclosing_class(function) else { continue };
            let plain = decorator_names(function).all(|d| {
                matches!(
                    d,
                    b"property"
                        | b"setter"
                        | b"getter"
                        | b"deleter"
                        | b"abstractmethod"
                        | b"cached_property"
                        | b"override"
                )
            });
            let Some(name) = function.child_token(IDENT) else { continue };
            if !plain
                || matches!(name.text(), b"__new__" | b"__init_subclass__" | b"__class_getitem__")
                || is_metaclass(class)
            {
                continue;
            }
            let Some(params) = function.child(PARAMETERS) else { continue };
            let first = params.children().next();
            let message = match first {
                Some(p) if p.kind() == STAR_PARAM => continue,
                Some(p) if p.kind() == PARAM => {
                    let Some(param) = p.child_token(IDENT) else { continue };
                    if param.text() == b"self" || param.text() == b"_self" || param.text() == b"_" {
                        continue;
                    }
                    let text = String::from_utf8_lossy(param.text()).into_owned();
                    format!(
                        "the first parameter of this method, `{text}`, receives the instance and is usually named `self`"
                    )
                }
                _ => continue,
            };
            let range = name.text_range();
            cx.report_span(Span::new(range.start, range.end), crate::symbol(function), message).emit();
        }
    }
}
