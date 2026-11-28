use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{arguments, callee};
use crate::scope::Scopes;

use super::info;

/// `datetime.now()` without a time zone returns the local wall-clock time as a naive value,
/// which says nothing about the zone it belongs to. Stored or compared with times from
/// another machine or season it is off by the offset; `datetime.now(timezone.utc)` or a
/// `ZoneInfo` makes an aware value. `datetime.today()` takes no time zone and always returns
/// a naive value. Reported are calls of `datetime.datetime.now` without arguments and of
/// `datetime.datetime.today`, as the file's imports name them.
pub(crate) struct NaiveDatetimeNow(RuleInfo);

impl NaiveDatetimeNow {
    pub(crate) fn new() -> Self {
        Self(info(
            "naive-datetime-now",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`datetime.now()` or `datetime.today()` makes a local time without a time zone",
        ))
    }
}

impl Default for NaiveDatetimeNow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NaiveDatetimeNow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !call.first_child().is_some_and(|c| c.text().ends_with(b"now") || c.text().ends_with(b"today"))
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let message = match callee(scopes, call).as_deref() {
                Some("datetime.datetime.now") if arguments(call).is_empty() => {
                    "`datetime.now()` returns a local time without a time zone"
                }
                Some("datetime.datetime.today") => {
                    "`datetime.today()` returns a local time without a time zone"
                }
                _ => continue,
            };
            cx.report(call, message).emit();
        }
    }
}
