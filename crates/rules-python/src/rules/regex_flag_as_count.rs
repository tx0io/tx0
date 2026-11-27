use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named, qualified};

/// `re.sub(pattern, repl, text, re.IGNORECASE)`: the fourth positional argument of
/// `re.sub` is `count`, not `flags`, so the flag is taken as a number, `2`, and limits the
/// replacements instead of changing the matching. `re.split` alike takes `maxsplit`
/// third. Passing `flags=` by keyword says what was meant.
pub(crate) struct RegexFlagAsCount(RuleInfo);

impl RegexFlagAsCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-flag-as-count",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an `re` flag is passed where `re.sub` or `re.split` take a count",
        ))
    }
}

impl Default for RegexFlagAsCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexFlagAsCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["re.sub", "re.subn", "re.split"]) {
            let Some(args) = Args::of(call) else { continue };
            let (at, what) = if name == "re.split" { (2, "maxsplit") } else { (3, "count") };
            let Some(arg) = args.positional.get(at) else { continue };
            let Some(scopes) = scopes.as_ref() else { continue };
            let Some(flag) = qualified(scopes, *arg).filter(|q| {
                q.starts_with("re.") && q[3..].chars().all(|c| c.is_ascii_uppercase() || c == '.')
            }) else {
                continue;
            };
            cx.report(*arg, format!("`{flag}` is taken as `{what}` here, not as a flag"))
                .note("pass it as `flags=`")
                .emit();
        }
    }
}
