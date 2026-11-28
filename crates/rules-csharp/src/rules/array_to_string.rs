use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARRAY_CREATION, IMPLICIT_ARRAY_CREATION};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls_named, one_line, unparen};
use crate::types::{is_array, type_of};

/// Arrays do not override `ToString`: `values.ToString()` gives `System.Int32[]`, whatever the
/// values. `string.Join(", ", values)` lists them.
pub(crate) struct ArrayToString(RuleInfo);

impl ArrayToString {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-to-string",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`ToString()` is called on an array, which gives its type name and not its elements",
        ))
    }
}

impl Default for ArrayToString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayToString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["ToString"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            if call.arg_count() != 0 {
                continue;
            }
            let array = [ARRAY_CREATION, IMPLICIT_ARRAY_CREATION].contains(&receiver.kind())
                || type_of(receiver).is_some_and(|t| is_array(&t));
            if array {
                let shown = one_line(cx, receiver);
                cx.report(call.node, format!("`{shown}` is an array; `ToString()` gives its type name"))
                    .note("use `string.Join`")
                    .emit();
            }
        }
    }
}
