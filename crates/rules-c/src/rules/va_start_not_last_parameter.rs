use tx0_c::kind::{DOT3, PARAM};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::facts::{Calls, function_of};

/// `void log(int level, const char *fmt, ...) { va_start(ap, level); ...`: the second
/// argument of `va_start` must be the parameter right before the `...`; with another one
/// the variable arguments are read from the wrong place.
pub(crate) struct VaStartNotLastParameter(RuleInfo);

impl VaStartNotLastParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "va-start-not-last-parameter",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`va_start` is given a parameter other than the last named one, which is undefined",
        ))
    }
}

impl Default for VaStartNotLastParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VaStartNotLastParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in Calls::named(cx, &[b"va_start"]) {
            let Some(args) = call.arguments() else { continue };
            let Some(given) = args.get(1).copied().map(crate::syntax::unparen) else { continue };
            if given.kind() != tx0_c::kind::NAME_REF {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let Some(declarator) =
                function.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
            else {
                continue;
            };
            let Some(params) = crate::types::definition_params(declarator) else { continue };
            if params.child_token(DOT3).is_none() {
                continue;
            }
            let Some(last) = params.children().filter(|c| c.kind() == PARAM).last() else { continue };
            let Some(name) = last
                .children()
                .find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
                .and_then(crate::syntax::declarator_name)
            else {
                continue;
            };
            if name.text() == given.text() {
                continue;
            }
            let (g, l) = (String::from_utf8_lossy(given.text()).into_owned(), crate::facts::name_of(name));
            cx.report(given, format!("`va_start` is given `{g}`, but the last named parameter is `{l}`"))
                .emit();
        }
    }
}
