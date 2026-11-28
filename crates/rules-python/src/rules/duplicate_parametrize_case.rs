use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, KEYWORD_ARG, LIST_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{arguments, callee};
use crate::scope::Scopes;
use crate::syntax::same_tokens;

use super::info;

/// A case listed twice in `parametrize` runs the same test twice and usually stands where a
/// different case was meant, after a copy and an edit that was forgotten. Compared are the
/// items of a literal list or tuple of cases, token by token.
pub(crate) struct DuplicateParametrizeCase(RuleInfo);

impl DuplicateParametrizeCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-parametrize-case",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`pytest.mark.parametrize` lists the same case twice",
        ))
    }
}

impl Default for DuplicateParametrizeCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateParametrizeCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_none_or(|c| !c.text().ends_with(b"parametrize")) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if callee(scopes, call).as_deref() != Some("pytest.mark.parametrize") {
                continue;
            }
            let args = arguments(call);
            let Some(cases) = args.iter().filter(|a| a.kind() != KEYWORD_ARG).nth(1) else { continue };
            if cases.kind() != LIST_EXPR && cases.kind() != TUPLE_EXPR {
                continue;
            }
            let items: Vec<_> = cases.children().collect();
            for (at, item) in items.iter().enumerate() {
                if items[..at].iter().any(|earlier| same_tokens(*earlier, *item)) {
                    cx.report(*item, "this case is listed before in the same `parametrize`").emit();
                }
            }
        }
    }
}
