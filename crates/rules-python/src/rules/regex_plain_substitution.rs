use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::STRING_LIT;
use tx0_rule::{Context, Rule};

use crate::api::arguments;
use crate::regex::patterns;
use crate::syntax::string_value;

use super::info;

/// `re.sub("-", "_", name)` compiles and runs a regular expression for what
/// `name.replace("-", "_")` does directly. Reported are calls of `re.sub` with three
/// positional arguments whose pattern and replacement are string literals without any
/// character that has a meaning in a pattern or a replacement, and without flags or a count.
pub(crate) struct RegexPlainSubstitution(RuleInfo);

impl RegexPlainSubstitution {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-plain-substitution",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "`re.sub` replaces a pattern without special characters, which `str.replace` does without a regular expression",
        ))
    }
}

impl Default for RegexPlainSubstitution {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexPlainSubstitution {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for pattern in patterns(cx) {
            if pattern.verbose {
                continue;
            }
            let args = arguments(pattern.call);
            let [_, replacement, _] = args.as_slice() else { continue };
            if !pattern.call.first_child().is_some_and(|c| c.text().ends_with(b"sub"))
                || replacement.kind() != STRING_LIT
            {
                continue;
            }
            let Some(replacement) = string_value(*replacement) else { continue };
            let plain_pattern =
                !pattern.value.is_empty() && pattern.value.chars().all(|c| !".^$*+?{}[]()|\\".contains(c));
            let plain_replacement = !replacement.value.contains(&b'\\');
            if plain_pattern && plain_replacement {
                cx.report(
                    pattern.call,
                    "this pattern has no special characters; `str.replace` does the same",
                )
                .emit();
            }
        }
    }
}
