use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{attributes, name_text};

use super::info;

/// A fact runs once without arguments; xUnit fails a `[Fact]` with parameters before it
/// starts, and `MSTest` does the same for a `[TestMethod]` without data rows. Parameterized
/// tests are `[Theory]` with data, or `[DataTestMethod]` with `[DataRow]`. A method that
/// also has `[Theory]` or a data attribute gets its parameters from there and is left alone.
pub(crate) struct FactWithParameters(RuleInfo);

impl FactWithParameters {
    pub(crate) fn new() -> Self {
        Self(info(
            "fact-with-parameters",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an xUnit `[Fact]` or MSTest `[TestMethod]` has parameters, which nothing supplies",
        ))
    }
}

impl Default for FactWithParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FactWithParameters {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Fact", "TestMethod"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            let attrs = attributes(method);
            // Data attributes, or `[Theory]` beside `[Fact]`, supply the parameters.
            let supplied = attrs
                .iter()
                .any(|a| a == "Theory" || a.ends_with("Data") || a == "DataRow" || a.ends_with("Source"));
            let fact =
                (attrs.iter().any(|a| a == "Fact") || attrs.iter().any(|a| a == "TestMethod")) && !supplied;
            if !fact {
                continue;
            }
            let has_params =
                method.child(PARAM_LIST).is_some_and(|l| l.children().any(|p| p.kind() == PARAM));
            if has_params {
                let name = name_text(method);
                cx.report(
                    method.child(NAME).unwrap_or(method),
                    format!("the test `{name}` has parameters that nothing supplies"),
                )
                .emit();
            }
        }
    }
}
