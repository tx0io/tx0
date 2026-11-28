use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `strncmp(arg, "--verbose", 6)`: only the first six characters of the literal are
/// compared, so `--verb` and `--verbatim` match as well. The length was probably counted
/// wrong or left from an earlier literal; `sizeof("--verbose") - 1` keeps them together.
///
/// The length must be a constant written with literals, positive and smaller than the
/// length of the literal.
pub(crate) struct StrncmpShortLength(RuleInfo);

impl StrncmpShortLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "strncmp-short-length",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`strncmp` compares fewer characters than the string literal it is given has",
        ))
    }
}

impl Default for StrncmpShortLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrncmpShortLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["strncmp", "strncasecmp"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"strncmp", b"strncasecmp"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [a, b, n] = args.as_slice() else { continue };
            let Some(text) = literal_string(*b).or_else(|| literal_string(*a)) else { continue };
            if text.contains(&b'\\') {
                continue;
            }
            let Some(length) = constant(*n) else { continue };
            let full = i128::try_from(text.len()).unwrap_or(i128::MAX);
            if length <= 0 || length >= full || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(*n, format!("`{name}` compares only {length} of the {full} characters of the literal"))
                .emit();
        }
    }
}
