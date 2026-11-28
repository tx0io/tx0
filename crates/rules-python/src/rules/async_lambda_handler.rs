use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, FUNCTION_DEF, IDENT, MODULE};
use tx0_rule::{Context, Rule};

use crate::defs::Params;
use crate::metrics::name_span;

use super::info;

/// The Lambda runtime for Python calls the handler and serializes what it returns; an `async`
/// handler returns a coroutine, which fails to serialize and never runs. The handler runs the
/// coroutine itself with `asyncio.run`.
pub(crate) struct AsyncLambdaHandler(RuleInfo);

impl AsyncLambdaHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-lambda-handler",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an AWS Lambda handler taking `event` and `context` is declared `async`, which the Python runtime does not await",
        ))
    }
}

impl Default for AsyncLambdaHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncLambdaHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("async def") || !cx.text().contains("context") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.child_token(ASYNC_KW).is_none() || def.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let Some(params) = Params::of(def) else { continue };
            let names: Vec<&[u8]> = params
                .positional
                .iter()
                .filter_map(|p| p.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
                .collect();
            let handler = crate::defs::name(def).is_some_and(|n| n.ends_with(b"handler"));
            if handler && names == [b"event".as_slice(), b"context"] {
                cx.report_span(
                    name_span(def),
                    crate::symbol(def),
                    "the Lambda runtime does not await an `async` handler",
                )
                .emit();
            }
        }
    }
}
