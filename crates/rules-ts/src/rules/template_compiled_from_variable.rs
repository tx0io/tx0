use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, TEMPLATE_EXPR, TEMPLATE_HEAD};

use super::info;
use crate::syntax::{arguments, operation, unparen};

/// Template engines run the expressions in a template's text. A template string built by
/// concatenation or substitution makes the inserted values part of that code, so a value
/// from a user can read data or run code on the server. Values belong in the data passed
/// when the template is rendered.
///
/// Reported are `compile`, `template`, `render` and `renderString` calls of Handlebars, Lodash,
/// EJS, Pug, Nunjucks and Mustache whose template argument is a template literal with
/// substitutions or a concatenation with values.
pub(crate) struct TemplateCompiledFromVariable(RuleInfo);

impl TemplateCompiledFromVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "template-compiled-from-variable",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a template is compiled from a string built with values, so those values can inject template code",
        ))
    }
}

impl Default for TemplateCompiledFromVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TemplateCompiledFromVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("compile") && !text.contains("template") && !text.contains("render") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if !matches!(
                target.text(),
                b"Handlebars.compile"
                    | b"handlebars.compile"
                    | b"_.template"
                    | b"ejs.render"
                    | b"ejs.compile"
                    | b"pug.compile"
                    | b"pug.render"
                    | b"nunjucks.renderString"
                    | b"Mustache.render"
                    | b"mustache.render"
            ) {
                continue;
            }
            let Some(template) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            let built = (template.kind() == TEMPLATE_EXPR
                && template.first_token().is_some_and(|t| t.kind() == TEMPLATE_HEAD))
                || operation(template)
                    .is_some_and(|o| o.operator == "+" && crate::syntax::has_name(template));
            if built {
                cx.report(template, "this template is built from values, which then run as template code")
                    .emit();
            }
        }
    }
}
