use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, ARROW_FUNCTION, FUNCTION_EXPR, JSX_OPENING_ELEMENT, OBJECT_EXPR};

use super::info;
use crate::jsx::{attribute, expression_value, tag_name};
use crate::syntax::unparen;

/// A context provider re-renders every consumer whenever its `value` changes identity. An
/// object or function literal written in the `value` attribute is new on every render of
/// the provider, so all consumers render again even when nothing changed. `useMemo` or
/// `useCallback` keeps the identity.
///
/// Reported are object, array and function literals as the `value` of an element whose name
/// ends with `.Provider`.
pub(crate) struct UnstableContextValue(RuleInfo);

impl UnstableContextValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "unstable-context-value",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a context provider is given a new object, array or function on every render",
        ))
    }
}

impl Default for UnstableContextValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnstableContextValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".Provider") {
            return;
        }
        for opening in cx.nodes_of(JSX_OPENING_ELEMENT) {
            let Some(element) = opening.parent() else { continue };
            if !tag_name(element).is_some_and(|n| n.ends_with(".Provider")) {
                continue;
            }
            let Some(value) = attribute(element, "value").and_then(expression_value).map(unparen) else {
                continue;
            };
            if [OBJECT_EXPR, ARRAY_EXPR, ARROW_FUNCTION, FUNCTION_EXPR].contains(&value.kind()) {
                cx.report(value, "this value is new on every render, so every consumer renders again").emit();
            }
        }
    }
}
