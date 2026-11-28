use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, qualified};
use crate::pytest::expecting;
use crate::scope::Scopes;

use super::info;

/// `pytest.warns(Warning)` and `self.assertWarns(Warning)` pass for any deprecation notice or
/// resource warning that happens to be emitted, not only the one the test is about. A
/// specific category, or `match=`, makes the check mean something.
pub(crate) struct WarnsBroadWarning(RuleInfo);

impl WarnsBroadWarning {
    pub(crate) fn new() -> Self {
        Self(info(
            "warns-broad-warning",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test expects the base class `Warning`, which any warning satisfies",
        ))
    }
}

impl Default for WarnsBroadWarning {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WarnsBroadWarning {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let blocks = expecting(cx, &mut scopes);
        for block in blocks {
            if !block.warning {
                continue;
            }
            let Some(args) = Args::of(block.call) else { continue };
            let Some(first) = args.positional.first() else { continue };
            if args.keyword("match").is_some() || block.call.text().windows(5).any(|w| w == b"Regex") {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if qualified(scopes, *first).as_deref() == Some("Warning") {
                cx.report(*first, "expecting `Warning` lets any warning pass the test").emit();
            }
        }
    }
}
