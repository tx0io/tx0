use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::ARRAY_EXPR;

use super::{info, vue};

/// Props declared as `props: ["size", "label"]` accept any value, so a wrong type passed by
/// a parent goes unnoticed until it breaks something. An object with a `type` for each
/// prop lets Vue warn in development and documents the component.
///
/// Reported are `props` options of components that are arrays.
pub(crate) struct UntypedProps(RuleInfo);

impl UntypedProps {
    pub(crate) fn new() -> Self {
        Self(info(
            "untyped-props",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a Vue component lists its props as an array of names, without types",
        ))
    }
}

impl Default for UntypedProps {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UntypedProps {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let Some(props) = vue::member(options, "props") else { continue };
            if vue::value(props).is_some_and(|p| p.kind() == ARRAY_EXPR) {
                cx.report(props, "these props are declared without types").emit();
            }
        }
    }
}
