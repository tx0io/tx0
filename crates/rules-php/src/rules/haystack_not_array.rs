use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{calls, unparen};

rule! {
    /// `in_array('admin', $role)` written as `in_array($role, 'admin')`: the array
    /// argument is a string or number literal, which PHP 8 rejects with a `TypeError`.
    /// The arguments were swapped. `in_array`, `array_search` and `array_key_exists` are
    /// checked.
    HaystackNotArray,
    "haystack-not-array",
    Default,
    Error,
    ["bug"],
    "the array argument of an array search is a scalar literal",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("in_array")
        && !cx.text().contains("array_search")
        && !cx.text().contains("key_exists")
    {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        if !matches!(call.name(), "in_array" | "array_search" | "array_key_exists" | "key_exists") {
            continue;
        }
        let Some(haystack) = call.arg(1) else { continue };
        let haystack = unparen(haystack);
        let scalar = haystack.kind() == INTERPOLATED_STRING
            || haystack.kind() == LITERAL
                && haystack.first_token().is_some_and(|t| matches!(t.kind(), STRING | INT | FLOAT));
        if scalar {
            found.push((call.node, haystack, call.name().to_owned()));
        }
    }
    for (call, haystack, name) in found {
        cx.report(haystack, format!("`{name}` searches in a scalar, not an array"))
            .label(call, "the call")
            .note("the needle comes first and the array second")
            .emit();
    }
}
