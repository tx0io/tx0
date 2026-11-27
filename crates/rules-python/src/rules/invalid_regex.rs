use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::Args;
use crate::regex::{check, patterns, replacement_problem};
use crate::syntax::{string_value, unparen};

/// `re.compile("(\d+")`, `re.sub(r"(\w+)", r"\2", text)`: a pattern written as a literal
/// that `re` refuses raises `re.error` every time the line runs, and so does a
/// replacement that refers to a group the pattern does not have.
///
/// Checked are literal patterns given to the functions of `re`, for unbalanced
/// parentheses, unclosed classes, repeats of nothing, backward ranges, unknown escapes
/// and group syntax, duplicate or undefined group names and references to missing
/// groups, and literal replacements of `re.sub` and `re.subn`. Patterns in verbose mode,
/// and calls whose flags are not plain `re` constants, are left alone.
pub(crate) struct InvalidRegex(RuleInfo);

impl InvalidRegex {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-regex",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a literal regular expression or replacement is one that `re` refuses",
        ))
    }
}

impl Default for InvalidRegex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvalidRegex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            let groups = match check(&pattern.value, pattern.bytes) {
                Ok(Some(groups)) => groups,
                Ok(None) => continue,
                Err(why) => {
                    cx.report(pattern.literal, format!("`re` refuses this pattern: {why}")).emit();
                    continue;
                }
            };
            if pattern.function != "re.sub" && pattern.function != "re.subn" {
                continue;
            }
            let Some(args) = Args::of(pattern.call) else { continue };
            let Some(replacement_node) = args.get(1, "repl").map(unparen) else { continue };
            let Some(replacement) = string_value(replacement_node) else { continue };
            let Ok(replacement) = String::from_utf8(replacement.value) else { continue };
            if let Some(why) = replacement_problem(&replacement, &groups) {
                cx.report(replacement_node, format!("`re` refuses this replacement: {why}")).emit();
            }
        }
    }
}
