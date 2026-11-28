use tx0_rule::Context;

use crate::syntax::{calls, string_value};

rule! {
    /// `preg_match('/admin/', $path)` or `preg_replace('/-/', '_', $s)`: a pattern without
    /// any special character matches a fixed string, which `str_contains` or
    /// `str_replace` find faster and without escaping questions.
    RegexForLiteral,
    "regex-for-literal",
    Strict,
    Note,
    ["performance"],
    "a regular expression matches only a fixed string",
}

/// The fixed text of a pattern such as `/abc/`, if it has no special characters and no
/// modifiers.
fn literal(pattern: &str) -> Option<&str> {
    let delimiter = pattern.chars().next()?;
    if delimiter.is_alphanumeric() || delimiter == '\\' || pattern.len() < 3 {
        return None;
    }
    let close = match delimiter {
        '(' => ')',
        '{' => '}',
        '[' => ']',
        '<' => '>',
        d => d,
    };
    let body = pattern.strip_prefix(delimiter)?.strip_suffix(close)?;
    let special = |c: char| "\\^$.[]|()?*+{}".contains(c) || c == close || c == delimiter;
    (!body.is_empty() && !body.chars().any(special)).then_some(body)
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("preg_") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        let instead = match call.name() {
            "preg_match" if call.arg_count() == 2 => "`str_contains`",
            "preg_replace" if call.arg_count() == 3 => "`str_replace`",
            "preg_split" if call.arg_count() == 2 => "`explode`",
            _ => continue,
        };
        let Some(arg) = call.arg(0) else { continue };
        let Some(pattern) = string_value(arg) else { continue };
        if let Some(text) = literal(&pattern) {
            found.push((arg, text.to_owned(), instead));
        }
    }
    for (arg, text, instead) in found {
        cx.report(arg, format!("the pattern only matches the text `{text}`"))
            .note(format!("use {instead}"))
            .emit();
    }
}
