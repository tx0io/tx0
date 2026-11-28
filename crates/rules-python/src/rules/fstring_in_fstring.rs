use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FSTRING, REPLACEMENT_FIELD, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// Since Python 3.12 an f-string may hold another f-string with the same quotes, and before
/// that with different ones. Either way the reader has to match nested braces and quotes to
/// see what is printed; a variable for the inner value reads more easily. Format
/// specifications such as `{x:>{width}}` are not affected.
pub(crate) struct FstringInFstring(RuleInfo);

impl FstringInFstring {
    pub(crate) fn new() -> Self {
        Self(info(
            "fstring-in-fstring",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an f-string is written inside a replacement field of another f-string",
        ))
    }
}

impl Default for FstringInFstring {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FstringInFstring {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FSTRING])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for fstring in cx.nodes_of(FSTRING) {
            let Some(literal) = fstring.parent().filter(|p| p.kind() == STRING_LIT) else { continue };
            // Only the outermost nested f-string is reported, once for all inside it.
            let fields = literal.ancestors().filter(|a| a.kind() == REPLACEMENT_FIELD).count();
            if fields == 1 {
                cx.report(fstring, "this f-string is nested in a replacement field of another f-string")
                    .emit();
            }
        }
    }
}
