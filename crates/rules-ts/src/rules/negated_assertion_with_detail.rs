use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// `expect(fn).to.not.throw(TypeError)` passes when `fn` throws nothing, but also when it
/// throws another error. `.not.have.property("a", 1)` passes when the property is missing
/// or has another value. Either the negation or the detail is too much.
///
/// Reported are Chai chains with `not` followed by `throw` with arguments, or `property`
/// or `ownPropertyDescriptor` with two arguments.
pub(crate) struct NegatedAssertionWithDetail(RuleInfo);

impl NegatedAssertionWithDetail {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-assertion-with-detail",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a negated Chai assertion also names a detail, so it passes for more reasons than intended",
        ))
    }
}

impl Default for NegatedAssertionWithDetail {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedAssertionWithDetail {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            if !found.negated() {
                continue;
            }
            let args = found.matcher_args().len();
            let detailed = match found.matcher() {
                Some("throw" | "throws" | "Throw") => args >= 1,
                Some("property" | "ownPropertyDescriptor") => args >= 2,
                _ => false,
            };
            if detailed {
                cx.report(found.end, "this negated assertion also passes when the detail differs").emit();
            }
        }
    }
}
