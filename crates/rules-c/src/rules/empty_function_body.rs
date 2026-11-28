use tx0_c::kind::{COMPOUND_STMT, FUNCTION_DEF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `void on_signal(int s) {}`: an empty body may be a stub never filled in or a hook
/// meant to do nothing; a comment in it tells which.
pub(crate) struct EmptyFunctionBody(RuleInfo);

impl EmptyFunctionBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-function-body",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function is defined with an empty body and no comment that says why",
        ))
    }
}

impl Default for EmptyFunctionBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyFunctionBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(FUNCTION_DEF).collect();
        for def in found {
            let Some(body) = def.children().last().filter(|b| b.kind() == COMPOUND_STMT) else { continue };
            if body.children().next().is_some() {
                continue;
            }
            let inner = cx.text_of(body).trim_start_matches('{').trim_end_matches('}');
            if !inner.trim().is_empty() {
                continue;
            }
            let Some((name, node)) = super::defined_name(def) else { continue };
            cx.report(node, format!("`{name}` has an empty body"))
                .note("say in a comment why it does nothing")
                .emit();
        }
    }
}
