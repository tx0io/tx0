use tx0_cpp::kind::{CLASS_SPEC, DOT3, EXPLICIT_KW, EXPLICIT_SPEC, NAME, PARAM_LIST};

use crate::cxx::{class_members, class_name, params, required_params, takes_own_class};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A constructor callable with one argument converts that argument's type to the class
/// wherever a conversion fits, as in a call `f(42)` for `void f(Widget)`. Marking it
/// `explicit` keeps the conversion to the places that ask for it. Copy and move constructors
/// and constructors from `std::initializer_list` are left alone.
pub(crate) struct ImplicitConvertingConstructor(RuleInfo);

impl ImplicitConvertingConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-converting-constructor",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a constructor that takes one argument is not `explicit`, so it converts implicitly",
        ))
    }
}

impl Default for ImplicitConvertingConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImplicitConvertingConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            for member in class_members(class) {
                let Some(function) = member.function else { continue };
                let Some(declared) = member.name().filter(|n| n.kind() == NAME && n.text() == name) else {
                    continue;
                };
                let all = params(function);
                let variadic = function.child(PARAM_LIST).is_some_and(|l| l.child_token(DOT3).is_some());
                let explicit = member.has(EXPLICIT_KW)
                    || member.specifiers.is_some_and(|s| s.child(EXPLICIT_SPEC).is_some());
                if all.is_empty()
                    || required_params(function) > 1
                    || variadic
                    || explicit
                    || member.defaulted().is_some()
                {
                    continue;
                }
                if takes_own_class(all[0], name) || cx.text_of(all[0]).contains("initializer_list") {
                    continue;
                }
                let class_name = String::from_utf8_lossy(name);
                cx.report(
                    declared,
                    format!("this constructor converts its argument to `{class_name}` implicitly"),
                )
                .note("mark it `explicit` unless the conversion is meant")
                .emit();
            }
        }
    }
}
