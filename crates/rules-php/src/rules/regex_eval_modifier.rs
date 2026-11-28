use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls, string_value};

/// `preg_replace('/(\w+)/e', ...)`: the `e` modifier evaluated the replacement as PHP
/// code, with the matched text in it, which made every such call a way to run injected
/// code. PHP 7 removed it, and the call now fails; `preg_replace_callback` does the job.
pub(crate) struct RegexEvalModifier(RuleInfo);

impl RegexEvalModifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-eval-modifier",
            Tier::Default,
            Level::Error,
            &["bug", "security", "cwe-95"],
            "a preg_replace pattern uses the removed modifier that evaluates the replacement as code",
        ))
    }
}

/// The modifiers of a delimited pattern.
fn modifiers(pattern: &str) -> Option<&str> {
    let trimmed = pattern.trim();
    let first = trimmed.chars().next()?;
    if first.is_ascii_alphanumeric() || first == '\\' {
        return None;
    }
    let closing = match first {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        other => other,
    };
    let end = trimmed[first.len_utf8()..].rfind(closing)? + first.len_utf8() + closing.len_utf8();
    let tail = &trimmed[end..];
    tail.chars().all(|c| c.is_ascii_alphabetic()).then_some(tail)
}

impl Rule for RegexEvalModifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx).filter(|c| c.name() == "preg_replace").collect();
        for call in found {
            let Some(arg) = call.arg(0) else { continue };
            let Some(pattern) = string_value(arg) else { continue };
            if !modifiers(&pattern).is_some_and(|m| m.contains('e')) {
                continue;
            }
            cx.report(arg, "this pattern uses the `e` modifier, which evaluates the replacement as PHP code")
                .note("PHP 7 removed the modifier; use `preg_replace_callback`")
                .emit();
        }
    }
}
