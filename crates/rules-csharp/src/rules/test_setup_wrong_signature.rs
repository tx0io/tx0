use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, PARAM, PARAM_LIST, PUBLIC_KW, STATIC_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{attributes, has_modifier, name_text, uses_namespace};
use crate::types::{type_child, type_text};

use super::info;

/// `MSTest` runs `[ClassInitialize]` and `[AssemblyInitialize]` only on public static methods
/// with one `TestContext` parameter, `[ClassCleanup]` and `[AssemblyCleanup]` on public
/// static methods, and `[TestInitialize]` and `[TestCleanup]` on public instance methods. A
/// method with another shape fails the test run or is ignored.
pub(crate) struct TestSetupWrongSignature(RuleInfo);

impl TestSetupWrongSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-setup-wrong-signature",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an MSTest setup or cleanup method has a signature the framework does not accept, so it never runs",
        ))
    }
}

impl Default for TestSetupWrongSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestSetupWrongSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["TestTools"]) {
            return;
        }
        if !uses_namespace(cx, "Microsoft.VisualStudio.TestTools") {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            let attrs = attributes(method);
            let params: Vec<_> = method
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .collect();
            let is_static = has_modifier(method, STATIC_KW);
            let public = has_modifier(method, PUBLIC_KW);
            let problem = if attrs.iter().any(|a| a == "ClassInitialize" || a == "AssemblyInitialize") {
                let context = params.len() == 1
                    && type_child(params[0]).map(type_text).is_some_and(|t| t.ends_with("TestContext"));
                (!(public && is_static && context))
                    .then_some("must be public static and take one `TestContext`")
            } else if attrs.iter().any(|a| a == "ClassCleanup" || a == "AssemblyCleanup") {
                (!(public && is_static)).then_some("must be public static")
            } else if attrs.iter().any(|a| a == "TestInitialize" || a == "TestCleanup") {
                (!public || is_static || !params.is_empty())
                    .then_some("must be a public instance method without parameters")
            } else {
                None
            };
            if let Some(problem) = problem {
                let name = name_text(method);
                cx.report(method.child(NAME).unwrap_or(method), format!("`{name}` {problem}")).emit();
            }
        }
    }
}
