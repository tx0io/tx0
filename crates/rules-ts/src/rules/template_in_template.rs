use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{TAGGED_TEMPLATE_EXPR, TEMPLATE_EXPR};

use super::{info, shape};

/// A template literal inside a substitution of another, as in `` `a ${b ? `c${d}` : ''}` ``,
/// nests quotes and braces so that it is hard to see where each string ends. Building the
/// inner string first, in a variable, reads more easily.
///
/// Only a template directly inside the substitution of another is reported, not one inside
/// a function or a tagged template there, which are separate pieces of code.
pub(crate) struct TemplateInTemplate(RuleInfo);

impl TemplateInTemplate {
    pub(crate) fn new() -> Self {
        Self(info(
            "template-in-template",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a template literal is inside a substitution of another",
        ))
    }
}

impl Default for TemplateInTemplate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TemplateInTemplate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TEMPLATE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for template in cx.nodes_of(TEMPLATE_EXPR) {
            if template.parent().is_some_and(|p| p.kind() == TAGGED_TEMPLATE_EXPR) {
                continue;
            }
            let outer = template
                .ancestors()
                .take_while(|a| !shape::is_function(*a) && a.kind() != TAGGED_TEMPLATE_EXPR)
                .any(|a| a.kind() == TEMPLATE_EXPR);
            if outer {
                cx.report(template, "this template literal is nested in a substitution of another").emit();
            }
        }
    }
}
