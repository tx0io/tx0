use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{parse, patterns};
use crate::syntax::recovered;

/// `new RegExp("(\\d+")`, `RegExp("x", "gg")`, `new RegExp(".", "q")`: the pattern or the
/// flags given to `RegExp` as string literals are malformed, so the call throws a
/// `SyntaxError` when it runs. A literal regular expression with the same mistake would be
/// rejected when the file is parsed; through `RegExp` it waits until that line runs.
///
/// Reported are unbalanced parentheses and brackets, quantifiers with nothing to repeat,
/// unknown flags, flags given twice, and `u` together with `v`.
pub(crate) struct RegexpBadArgument(RuleInfo);

impl RegexpBadArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "regexp-bad-argument",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`RegExp` is given a malformed pattern or unknown flags as literals, which throws",
        ))
    }
}

impl Default for RegexpBadArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexpBadArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter().filter(|p| !p.literal) {
            let node = cx.tree().node(found.node);
            if recovered(node) {
                continue;
            }
            if let Some(flags) = &found.flags
                && let Some(problem) = flag_problem(flags)
            {
                cx.report(node, problem).emit();
                continue;
            }
            let unicode = found.flags.as_deref().is_some_and(|f| f.contains('u') || f.contains('v'));
            if parse(&found.text, unicode).is_none() {
                cx.report(node, "the pattern given to `RegExp` is malformed, so this throws a `SyntaxError`")
                    .emit();
            }
        }
    }
}

fn flag_problem(flags: &str) -> Option<String> {
    for (i, c) in flags.char_indices() {
        if !"dgimsuvy".contains(c) {
            return Some(format!(
                "`{c}` is not a flag of regular expressions, so this throws a `SyntaxError`"
            ));
        }
        if flags[..i].contains(c) {
            return Some(format!("the flag `{c}` is given twice, so this throws a `SyntaxError`"));
        }
    }
    (flags.contains('u') && flags.contains('v'))
        .then(|| "the flags `u` and `v` cannot be combined, so this throws a `SyntaxError`".to_owned())
}
