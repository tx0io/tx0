use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::OBJECT_EXPR;

use super::{calls, info, vue};
use crate::syntax::{Constant, constant};

/// A default value is used when the parent does not pass the prop, which a required prop
/// forbids. One of the two is wrong: either the prop is optional, or the default is dead.
///
/// Reported are prop definitions of Vue components with `required: true` and a `default`.
pub(crate) struct RequiredPropWithDefault(RuleInfo);

impl RequiredPropWithDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "required-prop-with-default",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue prop is both required and given a default value, which can never be used",
        ))
    }
}

impl Default for RequiredPropWithDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequiredPropWithDefault {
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
                let Some(definition) = vue::value(prop).filter(|d| d.kind() == OBJECT_EXPR) else { continue };
                let required = calls::property(definition, "required")
                    .is_some_and(|r| constant(r) == Some(Constant::Bool(true)));
                if required && vue::member(definition, "default").is_some() {
                    cx.report(prop, format!("the prop `{name}` is required, so its default is never used"))
                        .emit();
                }
            }
        }
    }
}
