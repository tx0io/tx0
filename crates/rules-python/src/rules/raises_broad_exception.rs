use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, qualified};
use crate::pytest::expecting;
use crate::scope::Scopes;

use super::info;

/// `pytest.raises(Exception)` and `self.assertRaises(Exception)` pass for a typo, a
/// `TypeError` from a wrong call or any other failure, so the test does not show that the
/// intended error happened. A specific class, or `match=` on the message, does. Calls that
/// give `match` are left alone.
pub(crate) struct RaisesBroadException(RuleInfo);

impl RaisesBroadException {
    pub(crate) fn new() -> Self {
        Self(info(
            "raises-broad-exception",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test expects `Exception` or `BaseException` to be raised, which any error satisfies",
        ))
    }
}

impl Default for RaisesBroadException {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RaisesBroadException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let blocks = expecting(cx, &mut scopes);
        for block in blocks {
            if block.warning {
                continue;
            }
            let Some(args) = Args::of(block.call) else { continue };
            let Some(first) = args.positional.first() else { continue };
            if args.keyword("match").is_some() || block.call.text().windows(5).any(|w| w == b"Regex") {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if matches!(qualified(scopes, *first).as_deref(), Some("Exception" | "BaseException")) {
                cx.report(*first, "expecting `Exception` lets any error pass the test").emit();
            }
        }
    }
}
