use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use crate::syntax::Call;
use crate::types::type_of;

use super::info;

/// `DateTime`, `DateTimeOffset`, `TimeSpan`, `DateOnly` and `TimeOnly` never change, and
/// neither do the immutable collections: `date.AddDays(1)` returns a new date and leaves
/// `date` as it was. Calling such a method as a statement does nothing. The rule reports
/// these calls on variables whose declared type is one of these types, and on
/// `DateTime.Now`, `UtcNow` and `Today`.
pub(crate) struct IgnoredImmutableResult(RuleInfo);

impl IgnoredImmutableResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-immutable-result",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method of a date, time span or immutable collection is called for its result, and the result is dropped",
        ))
    }
}

impl Default for IgnoredImmutableResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredImmutableResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(
            cx,
            &["Add", "Subtract", "To", "Remove", "Insert", "Set", "Clear", "Push", "Negate", "Duration"],
        ) {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            let Some(receiver) = call.receiver else { continue };
            let name = String::from_utf8_lossy(call.name.text());
            // The name decides first: finding the type of the receiver costs far more.
            let (date_name, collection_name) =
                (DATE_METHODS.contains(&&*name), COLLECTION_METHODS.contains(&&*name));
            if !date_name && !collection_name {
                continue;
            }
            let receiver_text = receiver.text();
            let ty = type_of(receiver).unwrap_or_default();
            let date = DATE_TYPES.contains(&ty.trim_end_matches('?'))
                || [
                    &b"DateTime.Now"[..],
                    b"DateTime.UtcNow",
                    b"DateTime.Today",
                    b"DateTimeOffset.Now",
                    b"DateTimeOffset.UtcNow",
                ]
                .contains(&receiver_text);
            let immutable = (ty.starts_with("Immutable") || ty.starts_with("System.Collections.Immutable."))
                && !ty.contains("Builder");
            let fits = (date && date_name) || (immutable && collection_name);
            if fits {
                cx.report(
                    call.node,
                    format!("the result of `{name}` is dropped; the value itself does not change"),
                )
                .note("assign the result")
                .emit();
            }
        }
    }
}

const DATE_TYPES: [&str; 5] = ["DateTime", "DateTimeOffset", "TimeSpan", "DateOnly", "TimeOnly"];

const DATE_METHODS: [&str; 16] = [
    "AddDays",
    "AddMonths",
    "AddYears",
    "AddHours",
    "AddMinutes",
    "AddSeconds",
    "AddMilliseconds",
    "AddMicroseconds",
    "AddTicks",
    "Add",
    "Subtract",
    "ToUniversalTime",
    "ToLocalTime",
    "Negate",
    "Duration",
    "ToOffset",
];

const COLLECTION_METHODS: [&str; 11] = [
    "Add",
    "AddRange",
    "Remove",
    "RemoveAt",
    "RemoveAll",
    "RemoveRange",
    "Insert",
    "InsertRange",
    "SetItem",
    "Clear",
    "Push",
];
