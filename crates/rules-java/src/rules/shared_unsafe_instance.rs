use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, FIELD_DECL, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, names_type, simple_name};
use crate::scope::{Scopes, type_child};

/// A `static` field holding a `SimpleDateFormat`, a `Calendar`, a `MessageDigest` or a
/// regex `Matcher` shares an object that keeps state while it works between all threads.
/// Two threads formatting at once corrupt each other's result, often silently. A local
/// instance, a `ThreadLocal`, or a thread-safe class such as `DateTimeFormatter` avoids it.
pub(crate) struct SharedUnsafeInstance(RuleInfo);

impl SharedUnsafeInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-unsafe-instance",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a `static` field holds a formatter, calendar, digest or matcher, which is not thread-safe",
        ))
    }
}

impl Default for SharedUnsafeInstance {
    fn default() -> Self {
        Self::new()
    }
}

const UNSAFE: [&str; 8] = [
    "java.text.SimpleDateFormat",
    "java.text.DateFormat",
    "java.text.DecimalFormat",
    "java.text.NumberFormat",
    "java.util.Calendar",
    "java.util.GregorianCalendar",
    "java.security.MessageDigest",
    "java.util.regex.Matcher",
];

impl Rule for SharedUnsafeInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for field in cx.nodes_of(FIELD_DECL) {
            if !has_modifier(field, STATIC_KW) {
                continue;
            }
            let Some(ty) = type_child(field) else { continue };
            if !UNSAFE.iter().any(|q| names_type(&scopes, ty, q)) {
                continue;
            }
            let class = String::from_utf8_lossy(simple_name(ty).unwrap_or_default()).into_owned();
            for declarator in field.children().filter(|d| d.kind() == DECLARATOR) {
                let Some(name) = declarator.child(tx0_java::kind::NAME) else { continue };
                cx.report(name, format!("the `{class}` in this `static` field is shared between threads"))
                    .note("it keeps state while it works; use a local instance, a `ThreadLocal` or a thread-safe class")
                    .emit();
            }
        }
    }
}
