use tx0_c::kind::{DEFINE_DIRECTIVE, IDENT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::Define;

/// `#define SCALE(x, factor) ((x) * 2)`: one parameter never occurs in the body,
/// so the argument given for it is dropped, which is usually a slip in the body.
///
/// Macros that use none of their parameters, which stand in for code compiled out, are
/// left alone.
pub(crate) struct MacroParameterUnused(RuleInfo);

impl MacroParameterUnused {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-parameter-unused",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function-like macro uses some of its parameters in its body but not all",
        ))
    }
}

impl Default for MacroParameterUnused {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroParameterUnused {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> =
            cx.nodes_of(DEFINE_DIRECTIVE).filter_map(Define::of).filter(|d| d.params.is_some()).collect();
        for define in found {
            let params = define.param_names();
            let body = define.body_tokens();
            let used = |p: &[u8]| body.iter().any(|t| t.kind() == IDENT && t.text() == p);
            let unused: Vec<_> = params.iter().filter(|p| !used(p.text())).collect();
            if unused.is_empty() || unused.len() == params.len() {
                continue;
            }
            if body.iter().any(|t| t.text() == b"__VA_ARGS__" || t.text() == b"__VA_OPT__")
                && unused.is_empty()
            {
                continue;
            }
            let name = String::from_utf8_lossy(define.name.text()).into_owned();
            let param = String::from_utf8_lossy(unused[0].text()).into_owned();
            cx.report(define.node, format!("the parameter `{param}` of `{name}` is not used in its body"))
                .emit();
        }
    }
}
