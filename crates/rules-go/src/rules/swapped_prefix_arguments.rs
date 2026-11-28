use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `strings.HasPrefix("https://", url)`: the string comes first and the prefix second, so
/// this asks whether `url` is a prefix of the constant, which holds only for a few short
/// values such as `"http"` or `""`. The arguments are usually swapped; code that completes
/// a typed word against a fixed one asks this on purpose.
///
/// Reported are calls of `HasPrefix`, `HasSuffix`, `TrimPrefix`, `TrimSuffix`, `CutPrefix`
/// and `CutSuffix` of `strings` whose first argument is a constant string of the file and
/// whose second is not.
pub(crate) struct SwappedPrefixArguments(RuleInfo);

impl SwappedPrefixArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-prefix-arguments",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a constant is passed as the string and a variable as the prefix or suffix",
        ))
    }
}

impl Default for SwappedPrefixArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedPrefixArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"strings")
            || !(cx.text().contains("Prefix(") || cx.text().contains("Suffix("))
        {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"strings", function)) = called(&scopes, call) else { continue };
            if !matches!(
                function,
                b"HasPrefix" | b"HasSuffix" | b"TrimPrefix" | b"TrimSuffix" | b"CutPrefix" | b"CutSuffix"
            ) {
                continue;
            }
            let [s, affix] = arguments(call)[..] else { continue };
            if scopes.constant_string(s).is_some_and(|v| !v.is_empty())
                && scopes.constant_string(affix).is_none()
            {
                cx.report(call, "the constant is passed as the string and the variable as the affix")
                    .note("pass the string first, then the prefix or suffix")
                    .emit();
            }
        }
    }
}
