use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{ARROW_FUNCTION, CALL_EXPR};

use super::info;
use crate::syntax::{arguments, may_vary, member, recovered, unparen};

/// `(() => this.render()).bind(this)`: an arrow function takes `this` from where it is
/// written, and `bind` cannot change it, so binding one only makes a copy.
///
/// The fix drops `.bind(...)` when its only argument is the `this` value, read without
/// effects; it is safe. With more arguments, which `bind` would fix in place, there is no
/// fix.
pub(crate) struct ArrowBind(RuleInfo);

impl ArrowBind {
    pub(crate) fn new() -> Self {
        Self(info(
            "arrow-bind",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`bind` is called on an arrow function, whose `this` cannot change",
        ))
    }
}

impl Default for ArrowBind {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrowBind {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["bind"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only calls of `bind` are looked at.
        let text = cx.text();
        if !text.contains("bind") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, "bind")) = call.first_child().and_then(member) else { continue };
            let arrow = unparen(object);
            if arrow.kind() != ARROW_FUNCTION || recovered(call) {
                continue;
            }
            let args = arguments(call);
            let text = cx.text_of(object).to_owned();
            let report = cx.report(call, "binding an arrow function does not change its `this`");
            if let [this] = args.as_slice()
                && !may_vary(*this)
            {
                report.fix(Applicability::Safe, "remove `.bind(...)`", vec![replace(call, text)]).emit();
            } else {
                report.emit();
            }
        }
    }
}
