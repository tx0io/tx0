use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, CALL_EXPR, FUNCTION_EXPR, JSX_ATTRIBUTE};

use super::info;
use crate::jsx::{expression_value, tag_name};
use crate::syntax::unparen;

/// A function written in a JSX attribute is a new function on every render. Components
/// that compare props, such as those wrapped in `memo`, render again because of it.
/// `useCallback`, or a method bound once, keeps the same function. The cost matters only
/// for memoized children, which is why the rule is strict.
///
/// Reported are arrow functions, function expressions and `bind` calls as attribute values
/// of elements whose name starts with a capital letter.
pub(crate) struct JsxPropNewFunction(RuleInfo);

impl JsxPropNewFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "jsx-prop-new-function",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a JSX attribute is given a function created during render, with an arrow, `function` or `bind`",
        ))
    }
}

impl Default for JsxPropNewFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JsxPropNewFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("=>") && !cx.text().contains("function") && !cx.text().contains("bind") {
            return;
        }
        for attr in cx.nodes_of(JSX_ATTRIBUTE) {
            let Some(value) = expression_value(attr).map(unparen) else { continue };
            let fresh = value.kind() == ARROW_FUNCTION
                || value.kind() == FUNCTION_EXPR
                || (value.kind() == CALL_EXPR && crate::syntax::callee_name(value) == Some("bind"));
            if !fresh {
                continue;
            }
            let element = attr.parent().and_then(|o| {
                if o.kind() == tx0_ts::kind::JSX_OPENING_ELEMENT { o.parent() } else { Some(o) }
            });
            if element.and_then(tag_name).is_some_and(|n| n.starts_with(|c: char| c.is_ascii_uppercase())) {
                cx.report(attr, "this attribute gets a new function on every render").emit();
            }
        }
    }
}
