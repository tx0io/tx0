//! What the rules about date formats share: the format strings of calls and the letters
//! in them.

use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls, string_value};

/// The literal formats passed to `date`, `gmdate`, `date_format`, `DateTime::format` and
/// `DateTime::createFromFormat`'s output functions, with the node of each.
pub(crate) fn formats<'a>(cx: &Context<'a>) -> Vec<(SyntaxNode<'a>, String)> {
    let mut out = Vec::new();
    if !cx.text_has("date") && !cx.text_has("format(") {
        return out;
    }
    for call in calls(cx) {
        let arg = match call.name() {
            "date" | "gmdate" | "idate" => call.arg(0),
            "date_format" => call.arg(1),
            _ => None,
        };
        if let Some((arg, value)) = arg.and_then(|a| Some((a, string_value(a)?))) {
            out.push((arg, value));
        }
    }
    for call in cx.nodes_of(tx0_php::kind::METHOD_CALL) {
        if crate::syntax::lower_method_name(call).is_none_or(|n| n != "format") {
            continue;
        }
        let Some(arg) = crate::syntax::call_args(call).next() else { continue };
        let Some(value) = string_value(arg) else { continue };
        // `->format()` of other objects, such as money or intervals, uses other letters;
        // a date format has a year, month, day or hour letter.
        if value.contains('%') {
            continue;
        }
        // `$image->format('gif')`: the format of an image or a file, not of a date.
        let file_format = [
            "gif", "png", "jpg", "jpeg", "webp", "avif", "bmp", "svg", "tiff", "ico", "pdf", "json", "xml",
            "html", "csv", "txt", "yaml", "md",
        ];
        if file_format.iter().any(|f| value.eq_ignore_ascii_case(f)) {
            continue;
        }
        out.push((arg, value));
    }
    out
}

/// The format letters of a date format, without the characters escaped by a backslash.
pub(crate) fn letters(format: &str) -> Vec<char> {
    let mut out = Vec::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}
