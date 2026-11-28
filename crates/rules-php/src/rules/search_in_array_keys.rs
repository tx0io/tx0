use tx0_rule::Context;

use crate::syntax::{Call, calls};

rule! {
    /// `in_array($key, array_keys($map))`: building the list of keys and searching it
    /// takes time in proportion to the size of the array, where `array_key_exists($key,
    /// $map)` looks the key up directly. `in_array` over `array_values` is the same as
    /// over the array itself.
    SearchInArrayKeys,
    "search-in-array-keys",
    Recommended,
    Warning,
    ["performance"],
    "`in_array` searches the result of `array_keys` or `array_values`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("in_array") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "in_array") {
        let Some(inner) = call.arg(1).and_then(Call::of) else { continue };
        // `array_keys($a, $value)` searches values; only the plain form lists keys.
        match inner.name() {
            "array_keys" if inner.arg_count() == 1 => found.push((call.node, "use `array_key_exists`")),
            "array_values" if inner.arg_count() == 1 => found.push((call.node, "search the array itself")),
            _ => {}
        }
    }
    for (node, advice) in found {
        cx.report(node, "`in_array` searches a list built only for the search").note(advice).emit();
    }
}
