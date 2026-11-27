use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};

/// `jinja2.Environment(loader=...)`: Jinja does not escape values put into a template
/// unless told to, so text from users that holds markup ends up in the page as markup
/// (CWE-79). `autoescape=True`, or `select_autoescape()`, escapes it.
///
/// Reported are environments made without `autoescape` or with `autoescape=False`.
/// Calls that pass `**kwargs` are left alone, and so is a value in a variable.
pub(crate) struct TemplateAutoescapeOff(RuleInfo);

impl TemplateAutoescapeOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "template-autoescape-off",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "a Jinja environment does not escape the values put into templates",
        ))
    }
}

impl Default for TemplateAutoescapeOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TemplateAutoescapeOff {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["jinja2.Environment"]) {
            let Some(args) = Args::of(call) else { continue };
            let message = match args.keyword("autoescape") {
                None if args.unpacked || args.positional.len() > 15 => continue,
                None => "this Jinja environment does not escape values, since `autoescape` is not given",
                Some(v) if keyword_constant(v) == Some(Keyword::False) => {
                    "this Jinja environment is told not to escape values"
                }
                Some(_) => continue,
            };
            cx.report(call, message)
                .note("markup in values from users then reaches the page; pass `autoescape=True`")
                .emit();
        }
    }
}
