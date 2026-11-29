use tx0_rule::Context;

use crate::syntax::{calls, same_tokens_any_case};

rule! {
    /// `str_replace('-', '-', $s)`: the search and the replacement are the same, so the
    /// call returns its subject unchanged. One of the two was meant to differ.
    IdenticalReplacement,
    "identical-replacement",
    Default,
    Error,
    ["bug"],
    "a replacement call replaces text with the same text",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("replace") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        if !matches!(call.name(), "str_replace" | "str_ireplace" | "preg_replace" | "strtr") {
            continue;
        }
        if call.name() == "strtr" && call.arg_count() != 3 {
            continue;
        }
        let (Some(search), Some(replacement)) = (call.arg(0), call.arg(1)) else { continue };
        // Only literals: two variables with the same name may hold anything.
        if same_tokens_any_case(search, replacement)
            && crate::syntax::string_value(search).is_some()
            && call.name() != "preg_replace"
        {
            found.push((call.node, call.name().to_owned()));
        }
    }
    for (node, name) in found {
        cx.report(node, format!("`{name}` replaces the text with itself")).emit();
    }
}
