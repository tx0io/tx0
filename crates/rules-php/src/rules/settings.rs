//! What the rules about PHP settings share: the `ini_set` calls of a file and how their
//! values read.

use tx0_php::kind::{FALSE_KW, TRUE_KW};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls, int_value, literal_keyword, string_value};

/// The `ini_set` and `ini_alter` calls of a file with a literal setting name: the call,
/// the lowercase name and the value.
pub(crate) fn ini_settings<'a>(cx: &Context<'a>) -> Vec<(SyntaxNode<'a>, String, SyntaxNode<'a>)> {
    if !cx.text().contains("ini_") {
        return Vec::new();
    }
    calls(cx)
        .filter(|c| matches!(c.name(), "ini_set" | "ini_alter"))
        .filter_map(|c| Some((c.node, string_value(c.arg(0)?)?.to_ascii_lowercase(), c.arg(1)?)))
        .collect()
}

/// Whether a literal turns a setting off: `false`, `0`, `'0'`, `'off'`, `''`.
pub(crate) fn off(value: SyntaxNode<'_>) -> bool {
    literal_keyword(value) == Some(FALSE_KW)
        || int_value(value) == Some(0)
        || string_value(value)
            .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "0" | "off" | "false" | ""))
}

/// Whether a literal turns a setting on: `true`, `1`, `'1'`, `'on'`.
pub(crate) fn on(value: SyntaxNode<'_>) -> bool {
    literal_keyword(value) == Some(TRUE_KW)
        || int_value(value) == Some(1)
        || string_value(value).is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "1" | "on" | "true"))
}
