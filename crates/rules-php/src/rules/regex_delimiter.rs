use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls, string_value};

/// `preg_match('^\d+$', $s)`: the PCRE functions want the pattern between delimiters, as
/// `'/^\d+$/'`. A pattern that starts with a letter, a digit or a backslash, or has no
/// closing delimiter, makes the call fail with a warning and return `false`, which reads
/// as "no match".
pub(crate) struct RegexDelimiter(RuleInfo);

impl RegexDelimiter {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-delimiter",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a literal pattern passed to a preg function has no valid delimiters",
        ))
    }
}

pub(crate) const PREG: [&str; 6] =
    ["preg_match", "preg_match_all", "preg_replace", "preg_replace_callback", "preg_split", "preg_grep"];

/// Why a pattern's delimiters are wrong, if they are.
pub(crate) fn delimiter_problem(pattern: &str) -> Option<&'static str> {
    let trimmed = pattern.trim_start();
    let first = trimmed.chars().next()?;
    if first.is_ascii_alphanumeric() || first == '\\' {
        return Some("starts with a letter, digit or backslash instead of a delimiter");
    }
    let closing = match first {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        other => other,
    };
    let body = &trimmed[first.len_utf8()..];
    let end = body.rfind(closing)?;
    let modifiers = &body[end + closing.len_utf8()..];
    if !modifiers.chars().all(|c| c.is_ascii_alphabetic() || c.is_whitespace()) {
        return Some("has text after its closing delimiter that is not a modifier");
    }
    None
}

impl Rule for RegexDelimiter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx).filter(|c| PREG.contains(&c.name())).collect();
        for call in found {
            let Some(arg) = call.arg(0) else { continue };
            let Some(pattern) = string_value(arg) else { continue };
            let trimmed = pattern.trim_start();
            let missing_end = trimmed.chars().next().is_some_and(|first| {
                let closing = match first {
                    '(' => ')',
                    '[' => ']',
                    '{' => '}',
                    '<' => '>',
                    other => other,
                };
                !first.is_ascii_alphanumeric()
                    && first != '\\'
                    && !trimmed[first.len_utf8()..].contains(closing)
            });
            let problem =
                if missing_end { Some("has no closing delimiter") } else { delimiter_problem(&pattern) };
            let Some(problem) = problem else { continue };
            let name = call.name().to_owned();
            cx.report(arg, format!("the pattern of `{name}` {problem}"))
                .note("the call fails with a warning and returns false or null")
                .emit();
        }
    }
}
