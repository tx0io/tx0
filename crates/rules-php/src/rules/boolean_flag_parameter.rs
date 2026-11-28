use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{has_modifier, literal_keyword, variable_name};

rule! {
    /// `public function render($html = false)`: a boolean parameter makes calls read as
    /// `render(true)`, which says nothing at the call site, and usually means the function
    /// does two things. Two functions, or an enum, say what the caller wants. Private
    /// methods and closures are left alone.
    BooleanFlagParameter,
    "boolean-flag-parameter",
    Strict,
    Note,
    ["maintainability"],
    "a public function takes a boolean flag",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for function in cx.nodes_of(FUNCTION_DECL).chain(cx.nodes_of(METHOD_DECL)) {
        if function.kind() == METHOD_DECL
            && (has_modifier(function, PRIVATE_KW)
                || function.child(NAME).is_some_and(|n| n.text().starts_with(b"__")))
        {
            continue;
        }
        let Some(list) = function.child(PARAM_LIST) else { continue };
        for param in list.children().filter(|p| p.kind() == PARAM && p.child(MODIFIERS).is_none()) {
            let typed_bool = param.child(NAMED_TYPE).is_some_and(|t| t.text().eq_ignore_ascii_case(b"bool"));
            let default_bool = param
                .children()
                .last()
                .and_then(literal_keyword)
                .is_some_and(|k| k == TRUE_KW || k == FALSE_KW);
            if (typed_bool || default_bool)
                && let Some(var) = param.child(VARIABLE)
            {
                found.push((var, variable_name(var).unwrap_or_default().to_owned()));
            }
        }
    }
    for (var, name) in found {
        cx.report(var, format!("`${name}` is a boolean flag"))
            .note("split the function, or take an enum")
            .emit();
    }
}
