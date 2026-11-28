use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, PROPERTY_DECL};

use super::{angular, calls, info};

/// An alias gives an output two names, one in templates and one in the class, which
/// readers have to map in their heads, and searches for one miss the other.
///
/// Reported are `@Output` decorators given a string, and `output` calls given an `alias`,
/// in Angular classes.
pub(crate) struct OutputPublicNameDiffers(RuleInfo);

impl OutputPublicNameDiffers {
    pub(crate) fn new() -> Self {
        Self(info(
            "output-public-name-differs",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an Angular output is bound under another name than its property",
        ))
    }
}

impl Default for OutputPublicNameDiffers {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OutputPublicNameDiffers {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            let Some(body) = class.body() else { continue };
            for (_, decorator) in angular::decorated_members(body, "Output") {
                if angular::decorator_args(decorator)
                    .first()
                    .is_some_and(|a| crate::syntax::string_constant(*a).is_some())
                {
                    cx.report(decorator, "this output is bound under an alias").emit();
                }
            }
            for property in body.children().filter(|m| m.kind() == PROPERTY_DECL) {
                let Some(call) =
                    property.children().last().map(crate::syntax::unparen).filter(|c| c.kind() == CALL_EXPR)
                else {
                    continue;
                };
                if crate::syntax::callee(call).is_some_and(|c| c.text() == b"output")
                    && calls::args(call).iter().any(|a| calls::property(*a, "alias").is_some())
                {
                    cx.report(call, "this output is bound under an alias").emit();
                }
            }
        }
    }
}
