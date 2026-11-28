use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `x?.let { it }` gives back `x` itself, and `x.let { it }` does nothing at all.
pub(crate) struct IdentityLet(RuleInfo);

impl IdentityLet {
    pub(crate) fn new() -> Self {
        Self(info(
            "let-returns-argument",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`let { it }` returns its argument unchanged",
        ))
    }
}

impl Default for IdentityLet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdentityLet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if !matches!(call.name(), Some("let" | "run")) || call.arg_count() != 0 {
                continue;
            }
            let [lambda] = call.lambdas()[..] else { continue };
            let body = statements(lambda);
            let returns_argument = match (call.name(), lambda.child(LAMBDA_PARAMS), body.as_slice()) {
                (Some("let"), None, [only]) => only.kind() == NAME_REF && text(*only) == "it",
                (Some("let"), Some(params), [only]) => {
                    params.children().filter(|c| c.kind() == PARAM).count() == 1
                        && params.children().find(|c| c.kind() == PARAM).and_then(name_of)
                            == Some(text(*only))
                        && only.kind() == NAME_REF
                }
                (Some("run"), None, [only]) => only.kind() == THIS_EXPR && only.child_token(AT).is_none(),
                _ => false,
            };
            if !returns_argument {
                continue;
            }
            cx.report(node, format!("`{}` gives back its argument unchanged", one_line(node))).emit();
        }
    }
}
