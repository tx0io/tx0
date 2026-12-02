use crate::syntax::{calls_named, string_value};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;

/// The `char` overloads of `IndexOf`, `LastIndexOf`, `StartsWith`, `EndsWith`, `Contains`,
/// `Split` and `Replace` compare ordinally and skip the string machinery; `IndexOf(string)`
/// even compares by culture. A character literal says the same and runs faster.
/// `Contains`, `StartsWith` and `EndsWith` take a `char` only since .NET Core 2.1 and .NET
/// Standard 2.1, so they are reported only where every target framework has them.
pub(crate) struct SingleCharacterStringArgument(RuleInfo);

impl SingleCharacterStringArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-character-string-argument",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a one-character string is passed where an overload takes a `char`, such as `IndexOf(\"x\")` or `Split(\",\")`",
        ))
    }
}

impl Default for SingleCharacterStringArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleCharacterStringArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PROJECT)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["(\""]) {
            return;
        }
        for call in
            calls_named(cx, &["IndexOf", "LastIndexOf", "StartsWith", "EndsWith", "Contains", "Split"])
        {
            if call.receiver.is_none() || call.arg_count() != 1 {
                continue;
            }
            let newer = matches!(call.name.text(), b"Contains" | b"StartsWith" | b"EndsWith");
            if newer && !crate::version::modern_library(cx) {
                continue;
            }
            let Some(arg) = call.arguments().next() else { continue };
            let Some(value) = string_value(arg) else { continue };
            if value.chars().count() == 1 && arg.text().starts_with(b"\"") {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(arg, format!("`{name}` is given a one-character string where a `char` would do"))
                    .emit();
            }
        }
    }
}
