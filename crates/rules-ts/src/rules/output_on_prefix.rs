use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, PROPERTY_DECL};

use super::{angular, info};

/// In Angular templates an output is bound as `(picked)="onPicked()"`: the event is named
/// for what happened, the handler with `on`. An output called `onPicked` reads as a
/// handler and doubles the prefix in bindings.
///
/// Reported are outputs, declared with `@Output()` or `output()`, named `on` or starting
/// with `on` and a capital letter.
pub(crate) struct OutputOnPrefix(RuleInfo);

impl OutputOnPrefix {
    pub(crate) fn new() -> Self {
        Self(info(
            "output-on-prefix",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an Angular output is named with the prefix `on`, which templates reserve for handlers",
        ))
    }
}

impl Default for OutputOnPrefix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OutputOnPrefix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            let Some(body) = class.body() else { continue };
            let decorated: Vec<_> =
                angular::decorated_members(body, "Output").into_iter().map(|(m, _)| m).collect();
            let signals: Vec<_> = body
                .children()
                .filter(|m| m.kind() == PROPERTY_DECL)
                .filter(|m| {
                    m.children().last().map(crate::syntax::unparen).is_some_and(|c| {
                        c.kind() == CALL_EXPR
                            && crate::syntax::callee(c).is_some_and(|t| t.text() == b"output")
                    })
                })
                .collect();
            for member in decorated.into_iter().chain(signals) {
                let Some(name) = crate::syntax::member_name_token(member) else { continue };
                let text = crate::syntax::token_str(name);
                if text == "on"
                    || text
                        .strip_prefix("on")
                        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_uppercase()))
                {
                    cx.report_span(
                        crate::syntax::token_span(name),
                        crate::symbol(member),
                        format!("the output `{text}` is named like a handler"),
                    )
                    .emit();
                }
            }
        }
    }
}
