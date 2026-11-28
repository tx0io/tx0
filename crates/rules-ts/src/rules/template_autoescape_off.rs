use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, CALL_EXPR, NEW_EXPR};

use super::{calls, info};
use crate::syntax::{Constant, constant, operation};

/// Template engines escape the values they insert, so that text from users cannot add
/// tags or scripts to the page. Turning escaping off for a whole engine makes every
/// template a place for cross-site scripting.
///
/// Reported are `Handlebars.compile` with `noEscape: true`, `nunjucks.configure` and
/// `new nunjucks.Environment` with `autoescape: false`, `swig.setDefaults` with `autoescape:
/// false`, and assignments of a function to `Mustache.escape`.
pub(crate) struct TemplateAutoescapeOff(RuleInfo);

impl TemplateAutoescapeOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "template-autoescape-off",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a template engine is configured not to escape HTML, so values inserted into pages can inject markup",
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
        let text = cx.text();
        if !text.contains("scape") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let (key, value) = match target.text() {
                b"Handlebars.compile" | b"handlebars.compile" => ("noEscape", true),
                b"nunjucks.configure" | b"nunjucks.Environment" | b"swig.setDefaults" => {
                    ("autoescape", false)
                }
                _ => continue,
            };
            let off = calls::args(call).iter().any(|a| {
                calls::property(*a, key).is_some_and(|v| constant(v) == Some(Constant::Bool(value)))
            });
            if off {
                cx.report(call, "this template engine inserts values without escaping HTML").emit();
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=") else { continue };
            if matches!(op.left.text(), b"Mustache.escape" | b"mustache.escape")
                && super::react::is_plain_function(crate::syntax::unparen(op.right))
            {
                cx.report(assign, "this replaces Mustache's HTML escaping").emit();
            }
        }
    }
}
