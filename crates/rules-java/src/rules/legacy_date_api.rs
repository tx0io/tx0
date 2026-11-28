use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, news_of};
use crate::scope::Scopes;
use crate::types::names_class;

/// `java.util.Date`, `Calendar` and `SimpleDateFormat` are mutable, count months from 0,
/// mix time zones into values that have none, and the formatter is not thread-safe. The
/// `java.time` classes, added in Java 8, replace them.
///
/// Reported is the creation of a `Date`, `GregorianCalendar` or `SimpleDateFormat` and
/// `Calendar.getInstance()`.
pub(crate) struct LegacyDateApi(RuleInfo);

impl LegacyDateApi {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-date-api",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "dates are handled with Date, Calendar or SimpleDateFormat instead of java.time",
        ))
    }
}

impl Default for LegacyDateApi {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyDateApi {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR, tx0_java::kind::METHOD_CALL]).tokens(&[
            "Date",
            "GregorianCalendar",
            "SimpleDateFormat",
            "getInstance",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in news_of(cx, &["Date", "GregorianCalendar", "SimpleDateFormat"]) {
            let ty = new.child(tx0_java::kind::CLASS_TYPE);
            let legacy = ty.is_some_and(|t| {
                crate::decl::names_type(&scopes, t, "java.util.Date")
                    || crate::decl::names_type(&scopes, t, "java.util.GregorianCalendar")
                    || crate::decl::names_type(&scopes, t, "java.text.SimpleDateFormat")
            });
            if legacy {
                found.push((new, "the `java.time` classes replace this one"));
            }
        }
        for (node, call) in calls_named(cx, &["getInstance"]) {
            if call.receiver.is_some_and(|r| names_class(&scopes, r, "java.util.Calendar")) {
                found.push((node, "the `java.time` classes replace this one"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
