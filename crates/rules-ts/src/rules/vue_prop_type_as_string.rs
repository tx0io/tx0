use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::OBJECT_EXPR;

use super::{calls, info, vue};
use crate::syntax::string_constant;

/// Vue checks a prop's type with the constructor given in `type`, as `String` or `Number`.
/// A string such as `"String"` is not a constructor, so the check fails for every value,
/// or throws in development.
///
/// Reported are prop definitions whose `type`, or whose whole value, is a string literal.
pub(crate) struct VuePropTypeAsString(RuleInfo);

impl VuePropTypeAsString {
    pub(crate) fn new() -> Self {
        Self(info(
            "vue-prop-type-as-string",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue prop's `type` is a string such as `\"String\"` instead of the constructor `String`",
        ))
    }
}

impl Default for VuePropTypeAsString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VuePropTypeAsString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let Some(props) =
                vue::member(options, "props").and_then(vue::value).filter(|p| p.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            for (name, prop) in vue::members(props) {
                let Some(definition) = vue::value(prop) else { continue };
                let kind = if definition.kind() == OBJECT_EXPR {
                    calls::property(definition, "type")
                } else {
                    Some(definition)
                };
                if let Some(text) = kind.and_then(string_constant) {
                    cx.report(
                        prop,
                        format!("the type of `{name}` is the string \"{text}\", not a constructor"),
                    )
                    .emit();
                }
            }
        }
    }
}
