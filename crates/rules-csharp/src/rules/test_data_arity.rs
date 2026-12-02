use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ATTRIBUTE, ATTRIBUTE_ARG, ATTRIBUTE_ARGS, ATTRIBUTE_LIST, COLON, EQ, METHOD_DECL, MODIFIERS, NAMED_TYPE,
    PARAM, PARAM_LIST, PARAMS_KW,
};
use tx0_rule::{Context, Rule};

use crate::syntax::modifiers;

use super::info;

/// `[InlineData]`, `[TestCase]` and `[DataRow]` pass their values to the test's parameters
/// in order. A row with more or fewer values than there are parameters fails at run time,
/// and the case it was meant to test is never checked. Methods with a `params` array or
/// optional parameters (a default value or `[Optional]`), and rows with named properties such
/// as `Skip =`, are left alone.
pub(crate) struct TestDataArity(RuleInfo);

impl TestDataArity {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-data-arity",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a data row of a test has a different number of values than the test has parameters",
        ))
    }
}

impl Default for TestDataArity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestDataArity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["InlineData", "TestCase", "DataRow"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            let params: Vec<_> = method
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .collect();
            let flexible = params.iter().any(|p| {
                modifiers(*p).any(|t| t.kind() == PARAMS_KW)
                    || p.child_tokens().any(|t| t.kind() == EQ)
                    || p.descendants()
                        .filter(|a| a.kind() == ATTRIBUTE)
                        .filter_map(|a| a.child(NAMED_TYPE))
                        .any(|t| {
                            let name = t.text();
                            name.ends_with(b"Optional") || name.ends_with(b"DefaultParameterValue")
                        })
            });
            if flexible {
                continue;
            }
            let attrs = method
                .child(MODIFIERS)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|l| l.kind() == ATTRIBUTE_LIST)
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|a| a.kind() == ATTRIBUTE);
            for attr in attrs {
                let name = attr.child(NAMED_TYPE).map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
                if !matches!(name, b"InlineData" | b"TestCase" | b"DataRow") {
                    continue;
                }
                let args: Vec<_> = attr
                    .child(ATTRIBUTE_ARGS)
                    .into_iter()
                    .flat_map(tx0_syntax::SyntaxNode::children)
                    .filter(|a| a.kind() == ATTRIBUTE_ARG)
                    .collect();
                if args.iter().any(|a| a.child_tokens().any(|t| t.kind() == EQ || t.kind() == COLON)) {
                    continue;
                }
                let single_array = args.len() == 1 && args[0].text().starts_with(b"new");
                if args.len() != params.len() && !single_array && !(args.is_empty() && params.len() == 1) {
                    let shown = String::from_utf8_lossy(name).into_owned();
                    cx.report(
                        attr,
                        format!(
                            "`{shown}` passes {} value(s) to a test with {} parameter(s)",
                            args.len(),
                            params.len()
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}
