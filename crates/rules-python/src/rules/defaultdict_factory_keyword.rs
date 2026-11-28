use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};

/// `defaultdict(default_factory=list)`: `defaultdict` takes its factory by position only,
/// and passes keyword arguments on to `dict`, so this makes a plain dict with the single
/// entry `"default_factory": list` and no factory. Missing keys then raise `KeyError`.
pub(crate) struct DefaultdictFactoryKeyword(RuleInfo);

impl DefaultdictFactoryKeyword {
    pub(crate) fn new() -> Self {
        Self(info(
            "defaultdict-factory-keyword",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`defaultdict` gets its factory as `default_factory=`, which becomes a dict entry",
        ))
    }
}

impl Default for DefaultdictFactoryKeyword {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultdictFactoryKeyword {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["collections.defaultdict"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.positional.is_empty() && args.keyword("default_factory").is_some() {
                cx.report(
                    call,
                    "`default_factory=` becomes a dict entry here, and the `defaultdict` has no factory",
                )
                .note("pass the factory as the first positional argument")
                .emit();
            }
        }
    }
}
