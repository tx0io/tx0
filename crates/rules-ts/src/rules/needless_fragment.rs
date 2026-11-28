use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{JSX_ELEMENT, JSX_EXPRESSION, JSX_FRAGMENT};

use super::info;
use crate::jsx::{children, is_element, text_tokens};
use crate::syntax::recovered;

/// `<><Header /></>`, `<div><>{title}</></div>`: a fragment with a single element child,
/// or with a single expression directly inside an element, groups nothing and only adds
/// nesting.
///
/// A fragment around a single expression is left alone when it is the whole value of a
/// component, since a component may need to return an element where the expression
/// gives a string or array.
pub(crate) struct NeedlessFragment(RuleInfo);

impl NeedlessFragment {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-fragment",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a JSX fragment wraps a single element or sits directly inside another element",
        ))
    }
}

impl Default for NeedlessFragment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessFragment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[JSX_FRAGMENT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for fragment in cx.nodes_of(JSX_FRAGMENT) {
            let kids = children(fragment);
            let text = text_tokens(fragment).iter().any(|t| !t.text().iter().all(u8::is_ascii_whitespace));
            let single_element = kids.len() == 1 && is_element(kids[0]) && !text;
            let in_element = fragment.parent().is_some_and(|p| p.kind() == JSX_ELEMENT);
            let single_expression = kids.len() == 1 && kids[0].kind() == JSX_EXPRESSION && !text;
            if !(single_element || (in_element && single_expression)) || recovered(fragment) {
                continue;
            }
            let anchor = fragment.first_child().unwrap_or(fragment);
            cx.report(anchor, "this fragment groups nothing").emit();
        }
    }
}
