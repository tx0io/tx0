use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{DECLARATION_EXPR, EXPR_STMT, OUT_KW, REF_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::Call;
use crate::types::type_of;

/// Strings are immutable: `name.Trim();` returns a trimmed copy and leaves `name` as it is.
/// Without using the result the call does nothing. The methods checked are those that exist
/// only on strings among common types: `Trim`, `TrimStart`, `TrimEnd`, `ToUpper`, `ToLower`,
/// their invariant forms, `PadLeft`, `PadRight`, `Substring` and `Normalize`.
pub(crate) struct IgnoredStringResult(RuleInfo);

impl IgnoredStringResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-string-result",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of a string method is ignored, although strings never change",
        ))
    }
}

impl Default for IgnoredStringResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredStringResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const METHODS: [&str; 11] = [
            "Trim",
            "TrimStart",
            "TrimEnd",
            "ToUpper",
            "ToLower",
            "ToUpperInvariant",
            "ToLowerInvariant",
            "PadLeft",
            "PadRight",
            "Substring",
            "Normalize",
        ];
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            if call.receiver.is_none() || !METHODS.iter().any(|m| call.named(m)) {
                continue;
            }
            if !plausible_string_call(&call) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(call.node, format!("the result of `{name}` is ignored; strings never change"))
                .note("assign the result")
                .emit();
        }
    }
}

/// Whether a call can be the string method of its name: the receiver is known to be a
/// string, and the arguments fit the string method.
fn plausible_string_call(call: &Call<'_>) -> bool {
    let Some(receiver) = call.receiver else { return false };
    // Extension methods of the same names exist for other types, such as a fluent
    // `static T PadRight<T>(this T cell, int n)`, so the receiver must be known as a string.
    let fits = type_of(receiver).is_some_and(|t| t == "string" || t == "String");
    if !fits {
        return false;
    }
    let name = String::from_utf8_lossy(call.name.text()).into_owned();
    let max = match name.as_str() {
        "ToUpperInvariant" | "ToLowerInvariant" => 0,
        "PadLeft" | "PadRight" | "Substring" => 2,
        _ => 1,
    };
    call.arg_count() <= max
        && !call.args.descendants().any(|n| n.kind() == DECLARATION_EXPR)
        && !call.args.tokens().any(|t| t.kind() == OUT_KW || t.kind() == REF_KW)
}
