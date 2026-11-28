use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, react};

/// The convention `const [thing, setThing] = useState()` tells readers at a glance which
/// setter changes which state. A pair named otherwise has to be looked up.
///
/// Reported are `useState` pairs whose setter is not `set` followed by the state's name
/// with a capital first letter.
pub(crate) struct StateSetterNaming(RuleInfo);

impl StateSetterNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "state-setter-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the setter of a `useState` pair is not named after its state, as `value` and `setValue`",
        ))
    }
}

impl Default for StateSetterNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StateSetterNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for state in react::states(cx) {
            if !matches!(react::hook(state.call).as_deref(), Some("useState")) {
                continue;
            }
            let Some(value) = state.value else { continue };
            let value_text = String::from_utf8_lossy(value.text());
            let mut chars = value_text.chars();
            let Some(first) = chars.next() else { continue };
            let expected = format!("set{}{}", first.to_ascii_uppercase(), chars.as_str());
            let setter = String::from_utf8_lossy(state.setter.text());
            if setter != expected && !value_text.starts_with('_') {
                cx.report(
                    state.setter,
                    format!("the setter of `{value_text}` is conventionally named `{expected}`"),
                )
                .emit();
            }
        }
    }
}
