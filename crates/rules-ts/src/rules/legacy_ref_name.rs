use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::JSX_ATTRIBUTE;

use super::info;
use crate::jsx::{attribute_name, string_value};
use crate::syntax::recovered;

/// `<input ref="name" />` with `this.refs.name`: string refs were deprecated for years and
/// are removed in React 19, where the ref is never set. `useRef`, `createRef` or a callback
/// ref work in all versions.
///
/// Reported are `ref` attributes whose value is a string literal.
pub(crate) struct LegacyRefName(RuleInfo);

impl LegacyRefName {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-ref-name",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a JSX `ref` is given as a plain name in quotes, which current React ignores",
        ))
    }
}

impl Default for LegacyRefName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyRefName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[JSX_ATTRIBUTE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::imports_module(cx, crate::syntax::react_module) {
            return;
        }
        for attr in cx.nodes_of(JSX_ATTRIBUTE) {
            if attribute_name(attr).as_deref() != Some("ref")
                || string_value(attr).is_none()
                || recovered(attr)
            {
                continue;
            }
            cx.report(attr, "string refs are removed in current React; use `useRef` or `createRef`").emit();
        }
    }
}
