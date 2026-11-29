//! The finding that reports a failure of tx0 itself, such as a rule that panicked on a file.

use std::any::Any;

/// The rule id of findings that report a failure of tx0 itself.
pub const INTERNAL_RULE: &str = "tx0/core:internal";

/// The text of a panic, or "no message" when it has none.
#[must_use]
pub fn panic_text(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".to_owned())
}

/// The message of the finding that says `what` failed on a file because of `reason`.
#[must_use]
pub fn failure_message(what: &str, reason: &str) -> String {
    format!(
        "{what} failed on this file, so its findings here are missing ({reason}); this is a bug in tx0, please report it"
    )
}
