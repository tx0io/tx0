use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// A file that declares functions or classes without `declare(strict_types=1);`: calls
    /// from this file then convert arguments of the wrong scalar type silently, `'5 apples'`
    /// to `5`, where strict mode would throw a `TypeError` and show the bug. Templates and
    /// files without declarations are left alone.
    MissingStrictTypes,
    "missing-strict-types",
    Strict,
    Note,
    ["maintainability"],
    "a file with declarations does not enable strict types",
}

fn check(cx: &mut Context<'_>) {
    if cx.text().contains("strict_types") {
        return;
    }
    let first = [CLASS_DECL, INTERFACE_DECL, TRAIT_DECL, ENUM_DECL, FUNCTION_DECL]
        .into_iter()
        .flat_map(|k| cx.nodes_of(k))
        .filter_map(|d| d.child(NAME))
        .min_by_key(|n| n.text_range().start);
    let Some(first) = first else { return };
    if cx.nodes_of(INLINE_HTML_STMT).any(|s| {
        s.first_token().is_some_and(|t| t.kind() == INLINE_HTML && !t.text().trim_ascii().is_empty())
    }) {
        return;
    }
    cx.report(first, "this file does not declare `strict_types=1`")
        .note("start the file with `declare(strict_types=1);`")
        .emit();
}
