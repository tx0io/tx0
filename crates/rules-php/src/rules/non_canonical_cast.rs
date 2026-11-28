use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::CAST_EXPR;
use tx0_rule::Context;

rule! {
    /// `(integer)`, `(boolean)`, `(double)` and `(binary)` are other names of `(int)`,
    /// `(bool)`, `(float)` and `(string)`. PHP 8.5 deprecates them, so each use prints a
    /// notice. The fix writes the short name, which does the same.
    NonCanonicalCast,
    "non-canonical-cast",
    Recommended,
    Warning,
    ["maintainability"],
    "a cast is written with a long name that PHP 8.5 deprecates",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for cast in cx.nodes_of(CAST_EXPR) {
        let Some(token) = cast.first_token() else { continue };
        let word: String =
            String::from_utf8_lossy(token.text()).chars().filter(char::is_ascii_alphabetic).collect();
        let short = match word.to_ascii_lowercase().as_str() {
            "integer" => "int",
            "boolean" => "bool",
            "double" => "float",
            "binary" => "string",
            _ => continue,
        };
        let range = token.text_range();
        found.push((cast, Span::new(range.start, range.end), word, short));
    }
    for (cast, span, word, short) in found {
        cx.report(cast, format!("`({word})` is deprecated since PHP 8.5"))
            .fix(
                Applicability::Safe,
                format!("use `({short})`"),
                vec![Edit { span, replacement: format!("({short})") }],
            )
            .emit();
    }
}
