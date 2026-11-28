//! The types of literals, compared with builtin type annotations by rules that check
//! values against what an annotation promises.

use tx0_python::kind::{
    DICT_COMP, DICT_EXPR, FALSE_KW, FLOAT, IMAG, INT, LIST_COMP, LIST_EXPR, LITERAL, NONE_KW, SET_COMP,
    SET_EXPR, STRING_LIT, TRUE_KW, TUPLE_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::syntax::{plain_string, unparen};

/// What a literal or display is, in words for messages: `a string`, `a number` for an
/// integer, `a float`, `` `None` `` and so on; `None` for anything else.
pub(crate) fn literal_type(value: SyntaxNode<'_>) -> Option<&'static str> {
    let value = unparen(value);
    let kind = value.kind();
    if kind == STRING_LIT {
        return plain_string(value).map(|bytes| if bytes { "bytes" } else { "a string" });
    }
    if kind == LIST_EXPR || kind == LIST_COMP {
        return Some("a list");
    }
    if kind == DICT_EXPR || kind == DICT_COMP {
        return Some("a dict");
    }
    if kind == SET_EXPR || kind == SET_COMP {
        return Some("a set");
    }
    if kind == TUPLE_EXPR {
        return Some("a tuple");
    }
    if kind != LITERAL {
        return None;
    }
    match value.first_token()?.kind() {
        k if k == INT => Some("a number"),
        k if k == FLOAT => Some("a float"),
        k if k == IMAG => Some("a complex number"),
        k if k == TRUE_KW || k == FALSE_KW => Some("a boolean"),
        k if k == NONE_KW => Some("`None`"),
        _ => None,
    }
}

/// Whether a value of the kind `actual`, as [`literal_type`] names it, is accepted where
/// the builtin type `expected` is annotated, with the numeric promotions of the typing
/// rules: `bool` is an `int`, and an `int` is accepted as a `float` or `complex`.
pub(crate) fn fits(actual: &str, expected: &str) -> bool {
    match expected {
        "int" => matches!(actual, "a number" | "a boolean"),
        "float" => matches!(actual, "a number" | "a float" | "a boolean"),
        "complex" => matches!(actual, "a number" | "a float" | "a complex number" | "a boolean"),
        "bool" => actual == "a boolean",
        "str" => actual == "a string",
        "bytes" => actual == "bytes",
        "None" => actual == "`None`",
        "list" => actual == "a list",
        "dict" => actual == "a dict",
        "set" => actual == "a set",
        "tuple" => actual == "a tuple",
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::fits;

    #[test]
    fn promotions() {
        assert!(fits("a number", "float"));
        assert!(fits("a boolean", "int"));
        assert!(!fits("a float", "int"));
        assert!(!fits("a string", "int"));
        assert!(!fits("a number", "bool"));
        assert!(fits("a string", "Path"));
    }
}
