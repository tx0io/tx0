use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{EXPR_STMT, METHOD_CALL};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line};
use crate::types::{Type, type_of};

/// `in.read(buffer);` as a statement drops the number of bytes or characters read. A
/// stream may fill only part of the array, at the end of the data or whenever less is
/// available yet, and returns -1 at the end: code that goes on to use the whole buffer
/// works on stale or missing data. `readNBytes` or `DataInputStream.readFully` read the
/// whole amount, and a loop on the returned count handles partial reads.
///
/// Reported are `read` calls with an array as their first argument whose result is not
/// used.
pub(crate) struct IgnoredReadCount(RuleInfo);

impl IgnoredReadCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-read-count",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-252"],
            "the count returned by reading into an array is dropped, so partial reads go unnoticed",
        ))
    }
}

impl Default for IgnoredReadCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredReadCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child().filter(|e| e.kind() == METHOD_CALL) else { continue };
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("read")
                || !(call.arg_count() == 1 || call.arg_count() == 3)
                || call.receiver.is_none()
            {
                continue;
            }
            let Some(buffer) = call.arguments().next() else { continue };
            if type_of(&scopes, buffer) != Some(Type::Array) {
                continue;
            }
            let text = one_line(cx, buffer);
            cx.report(expr, format!("the number of elements read into `{text}` is dropped"))
                .note("the array may be filled only in part; use the count, or `readNBytes`")
                .emit();
        }
    }
}
