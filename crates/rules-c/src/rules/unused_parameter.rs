use tx0_c::kind::{FUNCTION_DEF, PARAM};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{DECLARATORS, declarator_name_node};
use crate::types::definition_params;

/// A function definition with a parameter whose name occurs nowhere in its body: callers
/// pass a value that does nothing, which may mean the function forgot to use it. Functions
/// that must have a given signature, as callbacks do, can leave the parameter unnamed or
/// mark it, `(void)name;` or an attribute with `unused` in it, to say so.
///
/// The name must occur nowhere in the body, also not in macros or branches of conditional
/// directives that are not read. Empty bodies are left alone, since stubs take parameters
/// by design.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a parameter of a function definition is never used in its body",
        ))
    }
}

impl Default for UnusedParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = def.children().last() else { continue };
            if body.children().next().is_none() {
                continue;
            }
            let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { continue };
            let Some(params) = definition_params(declarator) else { continue };
            let names: Vec<_> = params
                .children()
                .filter(|p| p.kind() == PARAM && !cx.text_of(*p).contains("unused"))
                .filter_map(|p| {
                    p.children().find(|c| DECLARATORS.contains(&c.kind())).and_then(declarator_name_node)
                })
                .collect();
            if names.is_empty() {
                continue;
            }
            let mut sorted: Vec<&[u8]> = names.iter().map(|n| n.text()).collect();
            sorted.sort_unstable();
            sorted.dedup();
            let counts = super::unused_label::uses_in(body, &sorted);
            for name in names {
                let Ok(index) = sorted.binary_search(&name.text()) else { continue };
                if counts[index] > 0 {
                    continue;
                }
                let text = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(name, format!("the parameter `{text}` is never used")).emit();
            }
        }
    }
}
